mod decision;
mod page;

use crate::cloud::CloudResourceRef;
use crate::snapshot::{
    s01::SectionKind,
    s02::{SweepCompletion, SweepSnapshot},
    s03::ObservationHistory,
    s04::TagHistory,
    snap::Snapshot,
};
pub use decision::{
    Confidence, KindState, QueryError, ResourceIdentity, Scope, ScopeCoverageState, Tag,
};
use inventory_core::{
    catalog::runtime::{KindNamePath, RuntimeCatalog},
    inventory::{AccountId, Kind, Region, ResourceId, ScopeOutcome, TagCoverage, TagSource},
    record::{Exclusions, MapRef, Record, RecordError, ValueRef},
};
use inventory_fleet_core::Partition;
pub use page::{InventoryPage, InventoryPageCursor, InventoryPageRequest, InventoryPageRow};
use sha2::{Digest, Sha256};
use std::{error::Error, fmt, ops::Range};
use tokio_util::sync::CancellationToken;

pub const MAX_PAGE_SIZE: usize = decision::MAX_PAGE_SIZE;
pub const MAX_RESOURCES: usize = decision::MAX_RESOURCES;
pub const MAX_TAGS_PER_RESOURCE: usize = decision::MAX_TAGS_PER_RESOURCE;
pub const MAX_PROVENANCE: usize = decision::MAX_PROVENANCE;
pub const MAX_QUERY_BYTES: usize = decision::MAX_QUERY_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelationError {
    Cancelled,
    Query(QueryError),
}

impl From<QueryError> for RelationError {
    fn from(error: QueryError) -> Self {
        Self::Query(error)
    }
}

impl fmt::Display for RelationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => formatter.write_str("relation query cancelled"),
            Self::Query(error) => write!(formatter, "relation query failed: {error:?}"),
        }
    }
}

impl Error for RelationError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provenance<'a> {
    ObservationHistory {
        source: &'a str,
        content_hash: &'a [u8; 32],
        first_seen: u64,
        last_changed: u64,
    },
    TagHistory {
        source: TagSource,
        coverage: TagCoverage,
        observed_at_ms: i64,
        last_complete_at_ms: Option<i64>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceRow<'a> {
    pub identity: ResourceIdentity<'a>,
    pub key: CloudResourceRef<'a>,
    pub scope: Scope<'a>,
    pub display_name: Option<&'a str>,
    pub schema: Option<&'a inventory_core::inventory::KindSchema>,
    pub record: &'a [u8],
    pub confidence: Confidence,
    pub tag_coverage: Option<TagCoverage>,
    pub tag_source: Option<TagSource>,
    pub tag_observed_at_ms: Option<i64>,
    pub tag_last_complete_at_ms: Option<i64>,
    tag_range: Range<usize>,
    provenance_range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relation<'a> {
    pub scope: Scope<'a>,
    pub as_of_ms: i64,
    coverage: ScopeCoverageState,
    resources: Vec<ResourceRow<'a>>,
    tags: Vec<Tag<'a>>,
    provenance: Vec<Provenance<'a>>,
    pub next: Option<ResourceIdentity<'a>>,
}

impl<'a> Relation<'a> {
    read_fields! {
        value coverage: ScopeCoverageState;
        borrow resources: &[ResourceRow<'a>];
        borrow tags: &[Tag<'a>];
    }

    pub(super) fn page_tags(&self, range: Range<usize>) -> Option<&[Tag<'a>]> {
        self.tags.get(range)
    }

    pub(super) fn page_provenance(&self, range: Range<usize>) -> Option<&[Provenance<'a>]> {
        self.provenance.get(range)
    }

    #[must_use]
    pub fn provenance(&self) -> &[Provenance<'a>] {
        &self.provenance
    }

    #[must_use]
    pub fn tags_for(&self, resource: &ResourceRow<'_>) -> Option<&[Tag<'a>]> {
        let resolved_resource = self.relation_row(resource)?;
        self.tags.get(resolved_resource.tag_range.clone())
    }

    #[must_use]
    pub fn provenance_for(&self, resource: &ResourceRow<'_>) -> Option<&[Provenance<'a>]> {
        let resolved_resource = self.relation_row(resource)?;
        self.provenance
            .get(resolved_resource.provenance_range.clone())
    }

    fn relation_row(&self, resource: &ResourceRow<'_>) -> Option<&ResourceRow<'a>> {
        self.resources
            .iter()
            .find(|candidate| std::ptr::eq(*candidate, resource))
    }
}

struct InventoryRecord<'a> {
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
    key: CloudResourceRef<'a>,
    record: &'a [u8],
}

struct HistoryEvidence<'a> {
    identity: ObservationHistory<'a>,
}

type ResourceKeyRef<'a> = CloudResourceRef<'a>;

struct TagEvidence<'a> {
    history: TagHistory<'a>,
}

pub(super) fn snapshot_fingerprint(snapshot: &Snapshot<'_>) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"inventory-page-cursor-v1\0");
    hash.update(snapshot.identity().partition.as_str().as_bytes());
    hash.update([0]);
    hash.update(snapshot.identity().catalog_digest);
    hash.update(snapshot.finished_at_ms().to_le_bytes());
    for frame in snapshot.manifest().frames {
        hash.update([frame.kind.byte(), frame.version]);
        hash.update(frame.count.to_le_bytes());
        hash.update(frame.digest);
    }
    hash.finalize().into()
}

pub fn query<'a>(
    snapshot: &'a Snapshot<'_>,
    catalog: &'a RuntimeCatalog<'_>,
    scope: Scope<'a>,
    after: Option<ResourceIdentity<'a>>,
    limit: usize,
    cancel: &CancellationToken,
) -> Result<Relation<'a>, RelationError> {
    let partition = validate_request(snapshot, catalog, &scope, (after.as_ref(), limit), cancel)?;
    let mut input = prepare_inventory(snapshot, &scope, cancel)?;
    let mut relation = Relation {
        scope,
        as_of_ms: snapshot.finished_at_ms(),
        coverage: input.coverage,
        resources: crate::try_vec_exact(limit.min(input.count), QueryError::Allocation)?,
        tags: Vec::new(),
        provenance: Vec::new(),
        next: None,
    };
    let mut has_more = false;

    for _ in 0..input.count {
        if cancel.is_cancelled() {
            return Err(RelationError::Cancelled);
        }
        let row = read_inventory_record(&mut input.decoder, partition)?;
        let key = row.key;
        if !scope_matches(&scope, row.account, row.region)
            || after.is_some_and(|cursor| key <= cursor_key(&cursor, partition))
        {
            continue;
        }
        if relation.resources.len() == limit {
            has_more = true;
            continue;
        }
        append_resource(&mut relation, &input, catalog, &row)?;
    }
    if matches!(input.shape, Some(3)) {
        input
            .decoder
            .skip()
            .map_err(|_| QueryError::MalformedSnapshot)?;
    }
    if input.decoder.position() != input.byte_len {
        return Err(QueryError::MalformedSnapshot.into());
    }
    relation.next = has_more
        .then(|| relation.resources.last().map(|resource| resource.identity))
        .flatten();
    if cancel.is_cancelled() {
        return Err(RelationError::Cancelled);
    }
    Ok(relation)
}

fn validate_request(
    snapshot: &Snapshot<'_>,
    catalog: &RuntimeCatalog<'_>,
    scope: &Scope<'_>,
    (after, limit): (Option<&ResourceIdentity<'_>>, usize),
    cancel: &CancellationToken,
) -> Result<Partition, RelationError> {
    if cancel.is_cancelled() {
        return Err(RelationError::Cancelled);
    }
    if snapshot.identity().catalog_digest != catalog.source_digest() {
        return Err(QueryError::CatalogMismatch.into());
    }
    validate_scope(snapshot, scope)?;
    if !decision::page_limit_is_admitted(limit) {
        return Err(QueryError::InvalidLimit.into());
    }
    let partition = snapshot.identity().partition;
    if let Some(cursor) = after {
        validate_identity(cursor, partition)?;
        if !scope_matches(scope, cursor.account, cursor.region) {
            return Err(QueryError::InvalidScope.into());
        }
    }

    Ok(partition)
}

struct InventoryInput<'a> {
    decoder: minicbor::Decoder<'a>,
    shape: Option<u64>,
    byte_len: usize,
    records_complete: bool,
    coverage: ScopeCoverageState,
    count: usize,
    as_of: u64,
    histories: Vec<HistoryEvidence<'a>>,
    tag_histories: Vec<TagEvidence<'a>>,
}

fn prepare_inventory<'a>(
    snapshot: &'a Snapshot<'_>,
    scope: &Scope<'_>,
    cancel: &CancellationToken,
) -> Result<InventoryInput<'a>, RelationError> {
    let partition = snapshot.identity().partition;
    let records = snapshot
        .section(SectionKind::Records)
        .ok_or(QueryError::MalformedSnapshot)?;
    if usize::try_from(records.frame.count).map_err(|_| QueryError::ResourceLimit)? > MAX_RESOURCES
    {
        return Err(QueryError::ResourceLimit.into());
    }
    let history_section = snapshot.section(SectionKind::History);
    let tags_section = snapshot.section(SectionKind::Tags);
    let sweep_section = snapshot
        .section(SectionKind::Sweep)
        .ok_or(QueryError::MalformedSnapshot)?;
    [
        Some(records.bytes),
        Some(sweep_section.bytes),
        history_section.map(|section| section.bytes),
        tags_section.map(|section| section.bytes),
    ]
    .into_iter()
    .flatten()
    .try_fold(0usize, |size, bytes| size.checked_add(bytes.len()))
    .filter(|size| *size <= MAX_QUERY_BYTES)
    .ok_or(QueryError::ResourceLimit)?;

    let histories = read_histories(snapshot, partition, cancel)?;
    let tag_histories = read_tag_histories(snapshot, partition, cancel)?;
    let mut decoder = minicbor::Decoder::new(records.bytes);
    let shape = decoder.array().map_err(|_| QueryError::MalformedSnapshot)?;
    if !matches!(shape, Some(2 | 3)) {
        return Err(QueryError::MalformedSnapshot.into());
    }
    let records_complete = decoder.bool().map_err(|_| QueryError::MalformedSnapshot)?;
    let sweep =
        SweepSnapshot::decode(sweep_section.bytes).map_err(|_| QueryError::MalformedSnapshot)?;
    let coverage = scope_coverage(&sweep, scope, records_complete);
    let encoded_count = decoder
        .array()
        .map_err(|_| QueryError::MalformedSnapshot)?
        .ok_or(QueryError::ResourceLimit)?;
    let count = usize::try_from(encoded_count).map_err(|_| QueryError::ResourceLimit)?;
    if count > MAX_RESOURCES {
        return Err(QueryError::ResourceLimit.into());
    }
    if u32::try_from(count) != Ok(records.frame.count) {
        return Err(QueryError::MalformedSnapshot.into());
    }
    let as_of =
        u64::try_from(snapshot.finished_at_ms()).map_err(|_| QueryError::MalformedSnapshot)?;
    Ok(InventoryInput {
        decoder,
        shape,
        byte_len: records.bytes.len(),
        records_complete,
        coverage,
        count,
        as_of,
        histories,
        tag_histories,
    })
}

fn append_resource<'a>(
    relation: &mut Relation<'a>,
    input: &InventoryInput<'a>,
    catalog: &'a RuntimeCatalog<'_>,
    row: &InventoryRecord<'a>,
) -> Result<(), RelationError> {
    let key = row.key;
    let schema = schema_for(catalog, row.kind);
    let kind = decision::kind_state(
        schema.map(|inner_schema| inner_schema.kind().as_str()),
        row.kind,
    );
    let identity = decision::resource_identity(row.account, row.region, &kind, row.id);
    let history = find_history(&input.histories, &key);
    let valid_history = match history.filter(|inner_history| {
        inner_history.identity.first_seen() <= input.as_of
            && inner_history.identity.last_changed() <= input.as_of
    }) {
        Some(present_history)
            if observation_hash_matches(row.record, present_history.identity.content_hash())? =>
        {
            Some(present_history)
        }
        _ => None,
    };
    let tag_history = find_tag_history(&input.tag_histories, &key)
        .filter(|item_history| item_history.observed_at_ms() <= relation.as_of_ms);
    let name = match (schema, valid_name_path(catalog, row.kind)) {
        (Some(_), Some(path)) => record_name(row.record, path)?,
        _ => None,
    };
    let (tag_range, provenance_range) = append_evidence(relation, valid_history, tag_history)?;
    let confidence = decision::confidence_for(
        matches!(kind, KindState::Unknown(_)),
        input.records_complete,
        valid_history.is_some(),
    );
    relation.resources.push(ResourceRow {
        identity,
        key,
        scope: Scope {
            partition: key.partition().as_str(),
            account: Some(row.account),
            region: Some(row.region),
        },
        display_name: name,
        schema,
        record: row.record,
        confidence,
        tag_range,
        tag_coverage: tag_history.map(TagHistory::coverage),
        tag_source: tag_history.map(TagHistory::source),
        tag_observed_at_ms: tag_history.map(TagHistory::observed_at_ms),
        tag_last_complete_at_ms: tag_history.and_then(TagHistory::last_complete_at_ms),
        provenance_range,
    });
    Ok(())
}

fn append_evidence<'a>(
    relation: &mut Relation<'a>,
    valid_history: Option<&HistoryEvidence<'a>>,
    tag_history: Option<&TagHistory<'a>>,
) -> Result<(Range<usize>, Range<usize>), RelationError> {
    let tags = &mut relation.tags;
    let provenance = &mut relation.provenance;
    let tag_start = tags.len();
    if let Some(present_history) = tag_history {
        if present_history.tags().len() > MAX_TAGS_PER_RESOURCE {
            return Err(QueryError::TagLimit.into());
        }
        tags.try_reserve_exact(present_history.tags().len())
            .map_err(|_| QueryError::Allocation)?;
        tags.extend(present_history.tags().iter().map(|tag| Tag {
            key: tag.key,
            value: tag.value,
        }));
    }
    let tag_end = tags.len();
    let provenance_start = provenance.len();
    if let Some(present_history) = valid_history {
        provenance
            .try_reserve(1)
            .map_err(|_| QueryError::Allocation)?;
        provenance.push(Provenance::ObservationHistory {
            source: present_history.identity.provenance(),
            content_hash: present_history.identity.content_hash(),
            first_seen: present_history.identity.first_seen(),
            last_changed: present_history.identity.last_changed(),
        });
    }
    if let Some(present_history) = tag_history {
        provenance
            .try_reserve(1)
            .map_err(|_| QueryError::Allocation)?;
        provenance.push(Provenance::TagHistory {
            source: present_history.source(),
            coverage: present_history.coverage(),
            observed_at_ms: present_history.observed_at_ms(),
            last_complete_at_ms: present_history.last_complete_at_ms(),
        });
    }
    if provenance.len().saturating_sub(provenance_start) > MAX_PROVENANCE {
        return Err(QueryError::ProvenanceLimit.into());
    }
    Ok((tag_start..tag_end, provenance_start..provenance.len()))
}

fn scope_coverage(
    sweep: &SweepSnapshot,
    scope: &Scope<'_>,
    records_complete: bool,
) -> ScopeCoverageState {
    let identity = sweep.identity();
    let account_count = identity
        .accounts()
        .iter()
        .filter(|account| {
            scope
                .account
                .is_none_or(|requested| account.as_str() == requested)
        })
        .count();
    let region_count = identity
        .regions()
        .iter()
        .filter(|region| {
            scope
                .region
                .is_none_or(|requested| region.as_str() == requested)
        })
        .count();
    let expected = account_count
        .checked_mul(region_count)
        .and_then(|count| count.checked_mul(identity.services().len()))
        .and_then(|count| count.checked_mul(identity.operations().len()));
    let (found, all_complete) = sweep
        .coverage()
        .iter()
        .filter(|entry| {
            scope
                .account
                .is_none_or(|account| entry.account().as_str() == account)
                && scope
                    .region
                    .is_none_or(|region| entry.region().as_str() == region)
        })
        .fold((0_usize, true), |(found, all_complete), entry| {
            (
                found.saturating_add(1),
                all_complete && entry.outcome() == ScopeOutcome::Complete,
            )
        });
    decision::scope_coverage_state(
        records_complete,
        expected,
        found,
        all_complete && identity.completion() == SweepCompletion::Complete,
    )
}

fn validate_scope(snapshot: &Snapshot<'_>, scope: &Scope<'_>) -> Result<(), QueryError> {
    if scope.partition != snapshot.identity().partition.as_str() {
        return Err(QueryError::InvalidScope);
    }
    if scope
        .account
        .is_some_and(|account| !AccountId::is_valid(account))
    {
        return Err(QueryError::InvalidScope);
    }
    if scope
        .region
        .is_some_and(|region| !region_valid(snapshot.identity().partition, region))
    {
        return Err(QueryError::InvalidScope);
    }
    Ok(())
}

fn validate_identity(
    identity: &ResourceIdentity<'_>,
    partition: Partition,
) -> Result<(), QueryError> {
    let kind = match identity.kind {
        KindState::Known(kind) | KindState::Unknown(kind) => kind,
    };
    if !AccountId::is_valid(identity.account)
        || !region_valid(partition, identity.region)
        || !Kind::is_valid(kind)
        || !ResourceId::is_valid(identity.id)
    {
        return Err(QueryError::InvalidScope);
    }
    Ok(())
}

fn region_valid(partition: Partition, region: &str) -> bool {
    region == "global"
        || (partition.accepts_region(region)
            && Region::is_valid(region)
            && !region.starts_with("eu-isoe-")
            && !region.starts_with("eusc-"))
}

fn scope_matches(scope: &Scope<'_>, account: &str, region: &str) -> bool {
    scope.account.is_none_or(|expected| expected == account)
        && scope.region.is_none_or(|expected| expected == region)
}

fn cursor_key<'a>(cursor: &ResourceIdentity<'a>, partition: Partition) -> ResourceKeyRef<'a> {
    let kind = match cursor.kind {
        KindState::Known(kind) | KindState::Unknown(kind) => kind,
    };
    CloudResourceRef::from_validated_legacy_parts(
        partition,
        cursor.account,
        cursor.region,
        kind,
        cursor.id,
    )
}

fn observation_hash_matches(record: &[u8], expected: &[u8; 32]) -> Result<bool, QueryError> {
    let map = MapRef::from_bytes_bounded(record).map_err(|error| map_record_error(&error))?;
    let resolved_record = Record::from_map_ref(map).map_err(|error| map_record_error(&error))?;
    let hash = resolved_record
        .content_hash(&Exclusions::none())
        .map_err(|error| map_record_error(&error))?;
    Ok(hash.as_bytes() == expected)
}

fn map_record_error(error: &RecordError) -> QueryError {
    if matches!(error, RecordError::Allocation) {
        QueryError::Allocation
    } else {
        QueryError::MalformedSnapshot
    }
}

fn schema_for<'a>(
    catalog: &'a RuntimeCatalog<'_>,
    kind: &str,
) -> Option<&'a inventory_core::inventory::KindSchema> {
    catalog
        .schemas()
        .iter()
        .find(|schema| schema.kind().as_str() == kind)
        .map(AsRef::as_ref)
}

fn valid_name_path<'a>(catalog: &'a RuntimeCatalog<'_>, kind: &str) -> Option<&'a KindNamePath> {
    catalog
        .name_paths()
        .iter()
        .find(|path| path.kind.as_str() == kind)
}

fn record_name<'a>(record: &'a [u8], path: &KindNamePath) -> Result<Option<&'a str>, QueryError> {
    let mut map = MapRef::from_bytes_bounded(record).map_err(|_| QueryError::MalformedSnapshot)?;
    let Some((name_field, parent_fields)) = path.path.split_last() else {
        return Ok(None);
    };
    for field in parent_fields {
        let value = map
            .get_field(*field)
            .map_err(|_| QueryError::MalformedSnapshot)?;
        let Some(ValueRef::Map(parent)) = value else {
            return Ok(None);
        };
        map = parent;
    }
    match map
        .get_field(*name_field)
        .map_err(|_| QueryError::MalformedSnapshot)?
    {
        Some(ValueRef::Text(name)) => Ok(Some(name)),
        Some(_) | None => Ok(None),
    }
}

trait HistoryEvidenceKey {
    fn history_key(&self, partition: Partition) -> ResourceKeyRef<'_>;
}

impl HistoryEvidenceKey for HistoryEvidence<'_> {
    fn history_key(&self, partition: Partition) -> ResourceKeyRef<'_> {
        history_key(self.identity.identity(), partition)
    }
}

impl HistoryEvidenceKey for TagEvidence<'_> {
    fn history_key(&self, partition: Partition) -> ResourceKeyRef<'_> {
        tag_history_key(&self.history, partition)
    }
}

fn read_history_section<'a, T>(
    snapshot: &'a Snapshot<'_>,
    kind: SectionKind,
    partition: Partition,
    cancel: &CancellationToken,
    mut decode: impl FnMut(&'a [u8]) -> Result<T, QueryError>,
) -> Result<Vec<T>, RelationError>
where
    T: HistoryEvidenceKey,
{
    let Some(section) = snapshot.section(kind) else {
        return Ok(Vec::new());
    };
    let count = usize::try_from(section.frame.count).map_err(|_| QueryError::ResourceLimit)?;
    if count > MAX_RESOURCES {
        return Err(QueryError::ResourceLimit.into());
    }
    let mut decoder = minicbor::Decoder::new(section.bytes);
    if decoder.array().map_err(|_| QueryError::MalformedSnapshot)?
        != Some(u64::try_from(count).map_err(|_| QueryError::ResourceLimit)?)
    {
        return Err(QueryError::MalformedSnapshot.into());
    }
    let mut entries = crate::try_vec_exact(count, QueryError::Allocation)?;
    for _ in 0..count {
        if cancel.is_cancelled() {
            return Err(RelationError::Cancelled);
        }
        let bytes = decoder.bytes().map_err(|_| QueryError::MalformedSnapshot)?;
        entries.push(decode(bytes)?);
    }
    if decoder.position() != section.bytes.len() {
        return Err(QueryError::MalformedSnapshot.into());
    }
    entries.sort_unstable_by(|left, right| {
        left.history_key(partition)
            .cmp(&right.history_key(partition))
    });
    if entries.windows(2).any(|pair| {
        pair.first().zip(pair.get(1)).is_some_and(|(left, right)| {
            left.history_key(partition) == right.history_key(partition)
        })
    }) {
        return Err(QueryError::MalformedSnapshot.into());
    }
    Ok(entries)
}

fn read_histories<'a>(
    snapshot: &'a Snapshot<'_>,
    partition: Partition,
    cancel: &CancellationToken,
) -> Result<Vec<HistoryEvidence<'a>>, RelationError> {
    read_history_section(snapshot, SectionKind::History, partition, cancel, |bytes| {
        let identity =
            ObservationHistory::decode(bytes).map_err(|_| QueryError::MalformedSnapshot)?;
        let key = identity.identity();
        validate_history_key(partition, key.account(), key.region(), key.kind(), key.id())?;
        Ok(HistoryEvidence { identity })
    })
}

fn read_tag_histories<'a>(
    snapshot: &'a Snapshot<'_>,
    partition: Partition,
    cancel: &CancellationToken,
) -> Result<Vec<TagEvidence<'a>>, RelationError> {
    read_history_section(snapshot, SectionKind::Tags, partition, cancel, |bytes| {
        let history = TagHistory::decode(bytes).map_err(|_| QueryError::MalformedSnapshot)?;
        let key = history.resource();
        validate_history_key(
            partition,
            key.account.as_str(),
            key.region.as_str(),
            key.kind.as_str(),
            key.id.as_str(),
        )?;
        Ok(TagEvidence { history })
    })
}

fn validate_history_key(
    partition: Partition,
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<(), QueryError> {
    CloudResourceRef::from_legacy_parts(partition, account, region, kind, id)
        .map(|_| ())
        .map_err(|_| QueryError::MalformedSnapshot)
}

fn find_history<'h, 's>(
    histories: &'h [HistoryEvidence<'s>],
    key: &ResourceKeyRef<'_>,
) -> Option<&'h HistoryEvidence<'s>> {
    histories
        .binary_search_by(|history| {
            history_key(history.identity.identity(), key.partition()).cmp(key)
        })
        .ok()
        .and_then(|index| histories.get(index))
}

fn history_key<'a>(
    identity: &crate::snapshot::s03::ResourceIdentity<'a>,
    partition: Partition,
) -> ResourceKeyRef<'a> {
    CloudResourceRef::from_validated_legacy_parts(
        partition,
        identity.account(),
        identity.region(),
        identity.kind(),
        identity.id(),
    )
}

fn tag_history_key<'a>(history: &'a TagHistory<'_>, partition: Partition) -> ResourceKeyRef<'a> {
    let key = history.resource();
    CloudResourceRef::from_validated_legacy_parts(
        partition,
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    )
}

fn find_tag_history<'h, 's>(
    histories: &'h [TagEvidence<'s>],
    key: &ResourceKeyRef<'_>,
) -> Option<&'h TagHistory<'s>> {
    histories
        .binary_search_by(|history| tag_history_key(&history.history, key.partition()).cmp(key))
        .ok()
        .and_then(|index| histories.get(index))
        .map(|evidence| &evidence.history)
}

fn read_inventory_record<'a>(
    decoder: &mut minicbor::Decoder<'a>,
    partition: Partition,
) -> Result<InventoryRecord<'a>, QueryError> {
    if decoder.array().map_err(|_| QueryError::MalformedSnapshot)? != Some(3)
        || decoder.array().map_err(|_| QueryError::MalformedSnapshot)? != Some(4)
    {
        return Err(QueryError::MalformedSnapshot);
    }
    let account = decoder.str().map_err(|_| QueryError::MalformedSnapshot)?;
    let region = decoder.str().map_err(|_| QueryError::MalformedSnapshot)?;
    let kind = decoder.str().map_err(|_| QueryError::MalformedSnapshot)?;
    let id = decoder.str().map_err(|_| QueryError::MalformedSnapshot)?;
    let key = CloudResourceRef::from_legacy_parts(partition, account, region, kind, id)
        .map_err(|_| QueryError::MalformedSnapshot)?;
    let record = decoder.bytes().map_err(|_| QueryError::MalformedSnapshot)?;
    MapRef::from_bytes_bounded(record).map_err(|_| QueryError::MalformedSnapshot)?;
    let context_type = decoder
        .datatype()
        .map_err(|_| QueryError::MalformedSnapshot)?;
    if context_type == minicbor::data::Type::Null {
        decoder.null().map_err(|_| QueryError::MalformedSnapshot)?;
    } else if context_type == minicbor::data::Type::Bytes {
        let bytes = decoder.bytes().map_err(|_| QueryError::MalformedSnapshot)?;
        MapRef::from_bytes_bounded(bytes).map_err(|_| QueryError::MalformedSnapshot)?;
    } else if context_type == minicbor::data::Type::Array {
        let count = decoder
            .array()
            .map_err(|_| QueryError::MalformedSnapshot)?
            .and_then(|count| usize::try_from(count).ok())
            .filter(|count| *count != 1 && *count <= crate::snapshot::s05::MAX_BOUND_CONTEXTS)
            .ok_or(QueryError::MalformedSnapshot)?;
        for _ in 0..count {
            let bytes = decoder.bytes().map_err(|_| QueryError::MalformedSnapshot)?;
            MapRef::from_bytes_bounded(bytes).map_err(|_| QueryError::MalformedSnapshot)?;
        }
    } else {
        return Err(QueryError::MalformedSnapshot);
    }
    Ok(InventoryRecord {
        account,
        region,
        kind,
        id,
        key,
        record,
    })
}

#[cfg(test)]
mod tests {
    use super::{Confidence, KindState, ResourceIdentity, Scope, Tag};
    use crate::cloud::{CloudProvider, CloudResourceRef};
    use inventory_fleet_core::Partition;

    #[test]
    fn legacy_partitioned_key_is_used_at_query_consumer_boundary() {
        let key = CloudResourceRef::from_validated_legacy_parts(
            Partition::AwsCn,
            "123456789012",
            "global",
            "AWS::EC2::VPC",
            "global-id",
        );
        assert_eq!(key.provider(), CloudProvider::Aws);
        assert_eq!(key.partition(), Partition::AwsCn);
        assert_eq!(key.scope(), "123456789012");
        assert_eq!(key.location(), "global");
        assert_eq!(key.kind(), "AWS::EC2::VPC");
        assert_eq!(key.id(), "global-id");
    }

    #[test]
    fn relation_types_keep_resource_identity_separate_from_display_name() {
        let left = ResourceIdentity {
            account: "123456789012",
            region: "global",
            kind: KindState::Known("aws::ec2::instance"),
            id: "i-left",
        };
        let right = ResourceIdentity {
            id: "i-right",
            ..left
        };
        assert_ne!(left, right);
        assert_eq!(left.region, "global");
    }

    #[test]
    fn unknown_kind_and_absent_evidence_remain_explicit() {
        let unknown = KindState::Unknown("vendor::new::resource");
        let identity = ResourceIdentity {
            account: "123456789012",
            region: "global",
            kind: unknown,
            id: "opaque",
        };
        let row = super::ResourceRow {
            identity,
            key: CloudResourceRef::from_validated_legacy_parts(
                Partition::Aws,
                "123456789012",
                "global",
                "aws::ec2::instance",
                "opaque",
            ),
            scope: Scope {
                partition: "aws",
                account: Some("123456789012"),
                region: Some("global"),
            },
            display_name: None,
            schema: None,
            record: &[],
            confidence: Confidence::Unknown,
            tag_range: 0..0,
            tag_coverage: None,
            tag_source: None,
            tag_observed_at_ms: None,
            tag_last_complete_at_ms: None,
            provenance_range: 0..0,
        };
        assert!(matches!(row.identity.kind, KindState::Unknown(_)));
        assert_eq!(row.display_name, None);
        assert_eq!(row.tag_coverage, None);
        let tags: &[Tag<'_>] = &[];
        assert!(tags.is_empty());
    }
}
