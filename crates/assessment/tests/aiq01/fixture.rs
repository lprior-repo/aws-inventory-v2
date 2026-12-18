use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s03::{ObservationHistory, ResourceIdentity};
use inventory_assessment::snapshot::s04::{TagHistory, TagPair};
use inventory_assessment::snapshot::s05::ReferenceSection;
use inventory_assessment::snapshot::s06::AuthoritySnapshot;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{
    AccountId, EpochMillis, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeOutcome,
    ServiceId, TagCoverage, TagSource,
};
use inventory_core::record::{KeyRef, Record, RecordBuilder, ValueRef};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, error::Error, io};

pub const CATALOG: &[u8] = include_bytes!("../../../../catalog/aws-api.catalog");

const ACCOUNT: &str = "123456789012";
const REGION: &str = "global";
pub const KNOWN_KIND: &str = "AWS::ApiOnly::CloudFormationStack";
const REQUIRED_BITMAP: u8 = 0x7f;

pub struct InventoryRow<'a> {
    pub kind: &'a str,
    pub id: &'a str,
    pub record: &'a Record,
}

pub struct HistorySpec<'a> {
    pub kind: &'a str,
    pub id: &'a str,
    pub first_seen: u64,
    pub last_changed: u64,
    pub provenance: &'a str,
    pub content_hash: Option<&'a [u8; 32]>,
}

pub struct TagSpec<'a> {
    pub kind: &'a str,
    pub id: &'a str,
    pub observed_at_ms: i64,
    pub key: &'a str,
    pub value: &'a str,
}

pub fn record_with_name(
    catalog: &RuntimeCatalog<'_>,
    kind: &str,
    name: &str,
) -> Result<Record, Box<dyn Error>> {
    let kind = Kind::parse(kind)?;
    let path = catalog
        .name_path(&kind)
        .ok_or_else(|| io::Error::other("catalog kind has no display-name path"))?;
    let (last, parents) = path
        .path
        .split_last()
        .ok_or_else(|| io::Error::other("catalog display-name path is empty"))?;
    let mut builder = RecordBuilder::new(4096, 64, 10)?;
    builder.begin_map(None)?;
    for field in parents {
        builder.begin_map(Some(KeyRef::Field(*field)))?;
    }
    builder.scalar(Some(KeyRef::Field(*last)), ValueRef::Text(name))?;
    for _ in 0..=parents.len() {
        builder.end()?;
    }
    Ok(builder.finish()?)
}

pub fn snapshot(
    catalog: &RuntimeCatalog<'_>,
    as_of_ms: i64,
    rows: &[InventoryRow<'_>],
    history: &[HistorySpec<'_>],
    tags: &[TagSpec<'_>],
) -> Result<Vec<u8>, Box<dyn Error>> {
    snapshot_with_records_complete(catalog, as_of_ms, rows, history, tags, true)
}

pub fn snapshot_with_records_complete(
    catalog: &RuntimeCatalog<'_>,
    as_of_ms: i64,
    rows: &[InventoryRow<'_>],
    history: &[HistorySpec<'_>],
    tags: &[TagSpec<'_>],
    records_complete: bool,
) -> Result<Vec<u8>, Box<dyn Error>> {
    snapshot_with_scope_coverage(
        catalog,
        as_of_ms,
        rows,
        history,
        tags,
        records_complete,
        SweepCompletion::Complete,
        Some(ScopeOutcome::Complete),
    )
}

pub fn snapshot_with_scope_coverage(
    catalog: &RuntimeCatalog<'_>,
    as_of_ms: i64,
    rows: &[InventoryRow<'_>],
    history: &[HistorySpec<'_>],
    tags: &[TagSpec<'_>],
    records_complete: bool,
    completion: SweepCompletion,
    scope_outcome: Option<ScopeOutcome>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    snapshot_with_scopes(
        catalog,
        as_of_ms,
        rows,
        history,
        tags,
        None,
        records_complete,
        completion,
        scope_outcome,
        None,
        None,
    )
}

pub fn snapshot_with_catalog_digest(
    catalog: &RuntimeCatalog<'_>,
    catalog_digest: &[u8; 32],
) -> Result<Vec<u8>, Box<dyn Error>> {
    snapshot_with_scopes(
        catalog,
        200,
        &[],
        &[],
        &[],
        None,
        true,
        SweepCompletion::Complete,
        Some(ScopeOutcome::Complete),
        None,
        Some(catalog_digest),
    )
}

pub fn snapshot_scoped(
    catalog: &RuntimeCatalog<'_>,
    as_of_ms: i64,
    rows: &[InventoryRow<'_>],
    scopes: &[(&str, &str)],
) -> Result<Vec<u8>, Box<dyn Error>> {
    snapshot_scoped_with_evidence(catalog, as_of_ms, rows, scopes, &[], &[])
}

pub fn snapshot_scoped_with_evidence(
    catalog: &RuntimeCatalog<'_>,
    as_of_ms: i64,
    rows: &[InventoryRow<'_>],
    scopes: &[(&str, &str)],
    history: &[HistorySpec<'_>],
    tags: &[TagSpec<'_>],
) -> Result<Vec<u8>, Box<dyn Error>> {
    if rows.len() != scopes.len() {
        return Err(io::Error::other("scoped fixture identities do not match rows").into());
    }
    snapshot_with_scopes(
        catalog,
        as_of_ms,
        rows,
        history,
        tags,
        None,
        true,
        SweepCompletion::Complete,
        Some(ScopeOutcome::Complete),
        Some(scopes),
        None,
    )
}

pub fn snapshot_scoped_with_tag_histories(
    catalog: &RuntimeCatalog<'_>,
    as_of_ms: i64,
    rows: &[InventoryRow<'_>],
    scopes: &[(&str, &str)],
    tag_histories: &[TagHistory<'_>],
) -> Result<Vec<u8>, Box<dyn Error>> {
    if rows.len() != scopes.len() {
        return Err(io::Error::other("scoped fixture identities do not match rows").into());
    }
    let encoded_tags = tag_histories
        .iter()
        .map(TagHistory::to_bytes)
        .collect::<Result<Vec<_>, _>>()?;
    snapshot_with_scopes(
        catalog,
        as_of_ms,
        rows,
        &[],
        &[],
        Some(&encoded_tags),
        true,
        SweepCompletion::Complete,
        Some(ScopeOutcome::Complete),
        Some(scopes),
        None,
    )
}



fn snapshot_with_scopes(
    catalog: &RuntimeCatalog<'_>,
    as_of_ms: i64,
    rows: &[InventoryRow<'_>],
    history: &[HistorySpec<'_>],
    tags: &[TagSpec<'_>],
    encoded_tags: Option<&[Vec<u8>]>,
    records_complete: bool,
    completion: SweepCompletion,
    scope_outcome: Option<ScopeOutcome>,
    scoped_rows: Option<&[(&str, &str)]>,
    identity_digest: Option<&[u8; 32]>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let digest = identity_digest.unwrap_or_else(|| catalog.source_digest());
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(digest)?;

    let mut accounts = Vec::new();
    let mut regions = Vec::new();
    if let Some(scopes) = scoped_rows {
        if scopes.len() != rows.len() {
            return Err(io::Error::other("scoped fixture identities do not match rows").into());
        }
        for (account, region) in scopes {
            accounts.push(AccountId::parse(account)?);
            regions.push(Region::parse(region)?);
        }
        accounts.sort();
        accounts.dedup();
        regions.sort();
        regions.dedup();
    } else {
        accounts.push(AccountId::parse(ACCOUNT)?);
        regions.push(Region::parse(REGION)?);
    }
    if accounts.is_empty() {
        accounts.push(AccountId::parse(ACCOUNT)?);
    }
    if regions.is_empty() {
        regions.push(Region::parse(REGION)?);
    }
    let service = ServiceId::parse("ec2")?;
    let operation = OperationId::parse("DescribeInstances")?;
    let sweep_identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: accounts.clone(),
        regions: regions.clone(),
        services: vec![service.clone()],
        operations: vec![operation.clone()],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(as_of_ms)?,
        completion,
        sweep_id: ResourceId::parse("aiq01-sweep")?,
    })?;
    let mut sweep_coverage = Vec::new();
    if let Some(scoped_rows) = scoped_rows.filter(|scopes| !scopes.is_empty()) {
        let scopes = scoped_rows.iter().copied().collect::<BTreeSet<_>>();
        for (account, region) in scopes {
            sweep_coverage.push(ScopeCoverage::new(
                AccountId::parse(account)?,
                Region::parse(region)?,
                service.clone(),
                operation.clone(),
                ScopeOutcome::Complete,
            ));
        }
    } else if let Some(outcome) =
        scope_outcome.or_else(|| scoped_rows.map(|_| ScopeOutcome::Complete))
    {
        sweep_coverage.push(ScopeCoverage::new(
            AccountId::parse(ACCOUNT)?,
            Region::parse(REGION)?,
            service,
            operation,
            outcome,
        ));
    }
    let sweep_coverage_count = u32::try_from(sweep_coverage.len())?;
    let sweep = SweepSnapshot::new(sweep_identity, sweep_coverage)?.to_bytes()?;

    let mut history_bytes = Vec::new();
    let mut history_encoder = minicbor::Encoder::new(&mut history_bytes);
    history_encoder.array(u64::try_from(history.len())?)?;
    for item in history {
        let matching_record = rows
            .iter()
            .find(|row| row.kind == item.kind && row.id == item.id)
            .ok_or_else(|| io::Error::other("history fixture has no matching resource"))?;
        let computed_hash = matching_record
            .record
            .content_hash(&inventory_core::record::Exclusions::none())?;
        let hash = item.content_hash.unwrap_or(computed_hash.as_bytes());
        let (account, region) = scoped_rows
            .and_then(|scopes| {
                rows.iter()
                    .position(|row| row.kind == item.kind && row.id == item.id)
                    .and_then(|index| scopes.get(index).copied())
            })
            .unwrap_or((ACCOUNT, REGION));
        let evidence = ObservationHistory::new(
            ResourceIdentity::new(account, region, item.kind, item.id)?,
            hash,
            item.first_seen,
            item.last_changed,
            item.provenance,
        )?;
        let mut encoded = Vec::new();
        evidence.encode(&mut encoded)?;
        history_encoder.bytes(&encoded)?;
    }

    let tag_scopes = tags
        .iter()
        .map(|item| {
            scoped_rows
                .and_then(|scopes| {
                    rows.iter()
                        .position(|row| row.kind == item.kind && row.id == item.id)
                        .and_then(|index| scopes.get(index).copied())
                })
                .unwrap_or((ACCOUNT, REGION))
        })
        .collect::<Vec<_>>();
    let mut tag_bytes = Vec::new();
    let mut tag_encoder = minicbor::Encoder::new(&mut tag_bytes);
    if let Some(encoded_tags) = encoded_tags {
        tag_encoder.array(u64::try_from(encoded_tags.len())?)?;
        for encoded in encoded_tags {
            tag_encoder.bytes(encoded)?;
        }
    } else {
        tag_encoder.array(u64::try_from(tags.len())?)?;
        for (item, (account, region)) in tags.iter().zip(tag_scopes) {
            let key = ResourceKey {
                account: AccountId::parse(account)?,
                region: Region::parse(region)?,
                kind: Kind::parse(item.kind)?,
                id: ResourceId::parse(item.id)?,
            };
            let evidence = TagHistory::new(
                key,
                TagCoverage::Complete,
                TagSource::Dedicated,
                item.observed_at_ms,
                Some(item.observed_at_ms),
                vec![TagPair {
                    key: item.key,
                    value: item.value,
                }],
            )?;
            tag_encoder.bytes(&evidence.to_bytes()?)?;
        }
    }

    let edges = ReferenceSection::new(Vec::new())?.encode_to_vec()?;
    let authority = AuthoritySnapshot {
        resource_count: 0,
        scopes: Vec::new(),
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    }
    .encode()?;

    let row_scopes = rows
        .iter()
        .enumerate()
        .map(|(index, _)| {
            scoped_rows
                .and_then(|scopes| scopes.get(index).copied())
                .unwrap_or((ACCOUNT, REGION))
        })
        .collect::<Vec<_>>();
    let mut records = Vec::new();
    let mut records_encoder = minicbor::Encoder::new(&mut records);
    records_encoder
        .array(2)?
        .bool(records_complete)?
        .array(u64::try_from(rows.len())?)?;
    for (row, (account, region)) in rows.iter().zip(row_scopes) {
        records_encoder
            .array(3)?
            .array(4)?
            .str(account)?
            .str(region)?
            .str(row.kind)?
            .str(row.id)?
            .bytes(row.record.as_bytes())?
            .null()?;
    }

    let tag_count = encoded_tags.map_or(tags.len(), <[Vec<u8>]>::len);
    let sections = vec![
        (SectionKind::Identity, 1, identity),
        (SectionKind::Sweep, sweep_coverage_count, sweep),
        (
            SectionKind::History,
            u32::try_from(history.len())?,
            history_bytes,
        ),
        (SectionKind::Tags, u32::try_from(tag_count)?, tag_bytes),
        (SectionKind::Edges, 0, edges),
        (SectionKind::Authority, 0, authority),
        (SectionKind::Records, u32::try_from(rows.len())?, records),
    ];
    seal(sections)
}

fn seal(sections: Vec<(SectionKind, u32, Vec<u8>)>) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut offsets = Vec::new();
    offsets.try_reserve_exact(sections.len())?;
    let mut offset = 4096_u64;
    for (_, _, bytes) in &sections {
        offsets.push(offset);
        offset = offset
            .checked_add(u64::try_from(bytes.len())?)
            .ok_or_else(|| io::Error::other("snapshot fixture length overflow"))?;
    }

    for _ in 0..16 {
        let frames = sections
            .iter()
            .zip(&offsets)
            .map(|((kind, count, bytes), offset)| {
                Ok(SectionFrame {
                    kind: *kind,
                    version: 1,
                    codec: SectionCodec::Cbor,
                    count: *count,
                    offset: *offset,
                    length: u64::try_from(bytes.len())?,
                    digest: Sha256::digest(bytes).into(),
                })
            })
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
        let file_length = sections
            .iter()
            .zip(&offsets)
            .try_fold(0_u64, |_, ((_, _, bytes), offset)| {
                offset.checked_add(u64::try_from(bytes.len()).ok()?)
            })
            .ok_or_else(|| io::Error::other("snapshot fixture length overflow"))?;
        let directory = SectionDirectory::build(REQUIRED_BITMAP, frames, file_length)?;
        let encoded_directory = directory.encode()?;
        let mut next_offsets = Vec::new();
        next_offsets.try_reserve_exact(sections.len())?;
        let mut cursor = u64::try_from(encoded_directory.len())?;
        for (_, _, bytes) in &sections {
            next_offsets.push(cursor);
            cursor = cursor
                .checked_add(u64::try_from(bytes.len())?)
                .ok_or_else(|| io::Error::other("snapshot fixture offset overflow"))?;
        }
        if next_offsets == offsets {
            let mut stream = encoded_directory;
            for (_, _, bytes) in &sections {
                stream.extend_from_slice(bytes);
            }
            if u64::try_from(stream.len())? != file_length {
                return Err(io::Error::other("snapshot fixture length changed").into());
            }
            return Ok(stream);
        }
        offsets = next_offsets;
    }
    Err(io::Error::other("snapshot fixture directory did not stabilize").into())
}
