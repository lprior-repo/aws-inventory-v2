use inventory_assessment::history::h05::{MAX_HISTORY_INPUT_BYTES, MAX_HISTORY_SNAPSHOTS};
use inventory_assessment::snapshot::{
    SnapshotIdentity,
    s01::{MAX_FILE_BYTES, SectionCodec, SectionDirectory, SectionFrame, SectionKind},
    s02::{
        MAX_SWEEP_COVERAGE, ScopeCoverage, SweepCodecError, SweepCompletion, SweepIdentity,
        SweepIdentityInput, SweepMode, SweepSnapshot,
    },
    s03::{ObservationHistory, ResourceIdentity},
    s04::{TagCodecError, TagHistory, TagPair},
    s05::ReferenceSection,
    s06::{AuthoritySnapshot, MAX_RESOURCE_COUNT},
    s08::Admission,
    snap,
};
use inventory_core::inventory::{
    AccountId, EpochMillis, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeOutcome,
    ServiceId, TagCoverage, TagSource,
};
use inventory_core::record::{Exclusions, Record};
use inventory_fleet_core::Partition;
use minicbor::Encoder;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

mod decision;
#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

pub(crate) use decision::{
    Checks, Decision, Listing, MAX_SEAL_ITERATIONS, Refusal, SEAL_START, first_refusal,
    fixed_point, scope_admitted,
};
pub(crate) use inventory_assessment::snapshot::s01::MAX_SECTION_BYTES;
pub(crate) const MAX_RESOURCES: u32 = MAX_RESOURCE_COUNT;
const REQUIRED_SECTIONS: u8 = 0x7f;
const SWEEP_ID: &str = "aws-inventory-snapshot";
const PROVENANCE: &str = "postgres";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Key {
    pub account: String,
    pub region: String,
    pub kind: String,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StoredRecord {
    pub key: Key,
    pub record: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StoredTag {
    pub coverage: TagCoverage,
    pub observed_at_ms: i64,
    pub last_complete_at_ms: Option<i64>,
    pub producer: TagSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StoredRow {
    pub key: Key,
    pub first_seen_ms: i64,
    pub last_changed_ms: i64,
    pub tags: Vec<(String, String)>,
    pub tag: Option<StoredTag>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StoredScope {
    pub account: String,
    pub region: String,
    pub service: String,
    pub operation: String,
    pub outcome: ScopeOutcome,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Read {
    pub catalog: Option<Vec<u8>>,
    pub records: Vec<StoredRecord>,
    pub rows: Vec<StoredRow>,
    pub rows_truncated: bool,
    pub scopes: Vec<StoredScope>,
}

pub(crate) fn fold_outcome(left: ScopeOutcome, right: ScopeOutcome) -> ScopeOutcome {
    decision::fold(left, right, ScopeOutcome::Partial)
}

pub(crate) fn checks(read: &Read, catalog: &[u8], started_ms: i64, finished_ms: i64) -> Checks {
    let max_resources = match usize::try_from(MAX_RESOURCE_COUNT) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    };
    Checks {
        catalog_matches: read.catalog.as_deref() == Some(catalog),
        started_ms,
        finished_ms,
        over_bounds: read.records.len() > max_resources
            || read.rows.len() > max_resources
            || read.rows_truncated
            || read.scopes.is_empty()
            || fold_coverage(&read.scopes).len() > MAX_SWEEP_COVERAGE,
        latest_stored_ms: read
            .rows
            .iter()
            .flat_map(|row| {
                let tag = row
                    .tag
                    .map(|tag| (tag.observed_at_ms, tag.last_complete_at_ms));
                [
                    Some(row.first_seen_ms),
                    Some(row.last_changed_ms),
                    tag.map(|(observed, _)| observed),
                    tag.and_then(|(_, complete)| complete),
                ]
            })
            .flatten()
            .max(),
    }
}

pub(crate) fn sorted_by_key<T>(items: &[T], key: impl Fn(&T) -> &Key) -> Result<Vec<&T>, Refusal> {
    let mut sorted = Vec::new();
    sorted
        .try_reserve_exact(items.len())
        .map_err(|_| Refusal::Bounds)?;
    sorted.extend(items);
    sorted.sort_unstable_by(|left, right| key(left).cmp(key(right)));
    if sorted
        .windows(2)
        .any(|pair| matches!(pair, [left, right] if key(left) == key(right)))
    {
        return Err(Refusal::Invalid);
    }
    Ok(sorted)
}

pub(crate) fn verified_hash(record: &[u8]) -> Result<[u8; 32], Refusal> {
    let resolved_record = Record::from_bytes(record.to_vec()).map_err(|_| Refusal::Invalid)?;
    let hash = resolved_record
        .content_hash(&Exclusions::none())
        .map_err(|_| Refusal::Invalid)?;
    Ok(*hash.as_bytes())
}

type ScopeTuple<'a> = (&'a str, &'a str, &'a str, &'a str);

pub(crate) fn fold_coverage(scopes: &[StoredScope]) -> BTreeMap<ScopeTuple<'_>, ScopeOutcome> {
    let mut folded = BTreeMap::new();
    for scope in scopes {
        let tuple = (
            scope.account.as_str(),
            scope.region.as_str(),
            scope.service.as_str(),
            scope.operation.as_str(),
        );
        folded
            .entry(tuple)
            .and_modify(|outcome| *outcome = fold_outcome(*outcome, scope.outcome))
            .or_insert(scope.outcome);
    }
    folded
}

pub(crate) type OwnedScopeTuple = (String, String, String, String);

pub(crate) fn fold_scope(
    folded: &mut BTreeMap<OwnedScopeTuple, ScopeOutcome>,
    scope: StoredScope,
) -> Result<(), Refusal> {
    let tuple = (scope.account, scope.region, scope.service, scope.operation);
    if let Some(outcome) = folded.get_mut(&tuple) {
        *outcome = fold_outcome(*outcome, scope.outcome);
        return Ok(());
    }
    if folded.len() >= MAX_SWEEP_COVERAGE {
        return Err(Refusal::Bounds);
    }
    folded.insert(tuple, scope.outcome);
    Ok(())
}

pub(crate) fn folded_scopes(folded: BTreeMap<OwnedScopeTuple, ScopeOutcome>) -> Vec<StoredScope> {
    folded
        .into_iter()
        .map(
            |((account, region, service, operation), outcome)| StoredScope {
                account,
                region,
                service,
                operation,
                outcome,
            },
        )
        .collect()
}

pub(crate) fn admitted_scopes<'a>(
    folded: &BTreeMap<ScopeTuple<'a>, ScopeOutcome>,
) -> (BTreeSet<(&'a str, &'a str)>, SweepCompletion) {
    let axis = |pick: fn(&ScopeTuple<'a>) -> &'a str| {
        folded.keys().map(pick).collect::<BTreeSet<_>>().len()
    };
    let per_scope = Some(
        folded
            .keys()
            .map(|tuple| (tuple.2, tuple.3))
            .collect::<BTreeSet<_>>()
            .len(),
    );
    let mut scopes: BTreeMap<(&str, &str), (usize, bool)> = BTreeMap::new();
    for (tuple, outcome) in folded {
        let entry = scopes.entry((tuple.0, tuple.1)).or_insert((0, true));
        entry.0 = entry.0.saturating_add(1);
        entry.1 = entry.1 && *outcome == ScopeOutcome::Complete;
    }
    let admitted = scopes
        .iter()
        .filter(|(_, (found, complete))| scope_admitted(*found, *complete, per_scope))
        .map(|(scope, _)| *scope)
        .collect::<BTreeSet<_>>();
    let whole = axis(|tuple| tuple.0)
        .checked_mul(axis(|tuple| tuple.1))
        .and_then(|count| count.checked_mul(per_scope?));
    let all_complete = folded
        .values()
        .all(|outcome| *outcome == ScopeOutcome::Complete);
    let completion = if scope_admitted(folded.len(), all_complete, whole) {
        SweepCompletion::Complete
    } else {
        SweepCompletion::Incomplete
    };
    (admitted, completion)
}

type Sections = [(SectionKind, u32, Vec<u8>); 7];

fn encoded(
    write: impl FnOnce(
        &mut Encoder<&mut Vec<u8>>,
    ) -> Result<(), minicbor::encode::Error<std::convert::Infallible>>,
) -> Result<Vec<u8>, Refusal> {
    let mut bytes = Vec::new();
    write(&mut Encoder::new(&mut bytes)).map_err(|_| Refusal::Invalid)?;
    Ok(bytes)
}

fn count(length: usize) -> Result<u32, Refusal> {
    u32::try_from(length).map_err(|_| Refusal::Bounds)
}

fn stored_time(ms: i64) -> Result<u64, Refusal> {
    u64::try_from(ms).map_err(|_| Refusal::Invalid)
}

fn resource_key(key: &Key) -> Result<ResourceKey, Refusal> {
    Ok(ResourceKey {
        account: AccountId::parse(&key.account).map_err(|_| Refusal::Invalid)?,
        region: Region::parse(&key.region).map_err(|_| Refusal::Invalid)?,
        kind: Kind::parse(&key.kind).map_err(|_| Refusal::Invalid)?,
        id: ResourceId::parse(&key.id).map_err(|_| Refusal::Invalid)?,
    })
}

fn invalid<E>(_: E) -> Refusal {
    Refusal::Invalid
}

fn sweep_section(
    folded: &BTreeMap<ScopeTuple<'_>, ScopeOutcome>,
    completion: SweepCompletion,
    started_ms: i64,
    finished_ms: i64,
    partition: Partition,
) -> Result<(u32, Vec<u8>), Refusal> {
    let mut coverage = Vec::new();
    coverage
        .try_reserve_exact(folded.len())
        .map_err(|_| Refusal::Bounds)?;
    let (mut accounts, mut regions, mut services, mut operations) = (
        BTreeSet::new(),
        BTreeSet::new(),
        BTreeSet::new(),
        BTreeSet::new(),
    );
    for ((account, region, service, operation), outcome) in folded {
        let entry = ScopeCoverage::new(
            AccountId::parse(account).map_err(invalid)?,
            Region::parse(region).map_err(invalid)?,
            ServiceId::parse(service).map_err(invalid)?,
            OperationId::parse(operation).map_err(invalid)?,
            *outcome,
        );
        accounts.insert(entry.account().clone());
        regions.insert(entry.region().clone());
        services.insert(entry.service().clone());
        operations.insert(entry.operation().clone());
        coverage.push(entry);
    }
    let sweep_error = |error| match error {
        SweepCodecError::Bounds | SweepCodecError::Bytes => Refusal::Bounds,
        SweepCodecError::Invalid | SweepCodecError::Allocation | SweepCodecError::Encode => {
            Refusal::Invalid
        }
    };
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition,
        accounts: accounts.into_iter().collect(),
        regions: regions.into_iter().collect(),
        services: services.into_iter().collect(),
        operations: operations.into_iter().collect(),
        mode: SweepMode::Full,
        started_at: EpochMillis::new(started_ms).map_err(|_| Refusal::Clock)?,
        finished_at: EpochMillis::new(finished_ms).map_err(|_| Refusal::Clock)?,
        completion,
        sweep_id: ResourceId::parse(SWEEP_ID).map_err(invalid)?,
    })
    .map_err(sweep_error)?;
    let sweep = SweepSnapshot::new(identity, coverage).map_err(sweep_error)?;
    Ok((
        count(sweep.coverage().len())?,
        sweep.to_bytes().map_err(sweep_error)?,
    ))
}

fn tag_refusal(error: TagCodecError) -> Refusal {
    match error {
        TagCodecError::TooManyTags => Refusal::Bounds,
        TagCodecError::Bytes
        | TagCodecError::SizeOverflow
        | TagCodecError::Malformed
        | TagCodecError::Version(_)
        | TagCodecError::UnknownCoverage(_)
        | TagCodecError::UnknownSource(_)
        | TagCodecError::InvalidResource
        | TagCodecError::InvalidTimestamps
        | TagCodecError::InvalidTag
        | TagCodecError::DuplicateTag
        | TagCodecError::NonCanonical
        | TagCodecError::Trailing
        | TagCodecError::Allocation
        | TagCodecError::Encode => Refusal::Invalid,
    }
}

struct Histories {
    history: Vec<Vec<u8>>,
    tags: Vec<Vec<u8>>,
}

fn encode_histories(
    records: &[&StoredRecord],
    rows: &[&StoredRow],
    admitted: &BTreeSet<(&str, &str)>,
) -> Result<Histories, Refusal> {
    let mut history = Vec::new();
    history
        .try_reserve_exact(records.len())
        .map_err(|_| Refusal::Bounds)?;
    let mut tags = Vec::new();
    records.iter().zip(rows).try_for_each(|(record, row)| {
        let key = &row.key;
        let hash = verified_hash(&record.record)?;
        let mut entry = Vec::new();
        ObservationHistory::new(
            ResourceIdentity::new(&key.account, &key.region, &key.kind, &key.id)
                .map_err(|_| Refusal::Invalid)?,
            &hash,
            stored_time(row.first_seen_ms)?,
            stored_time(row.last_changed_ms)?,
            PROVENANCE,
        )
        .and_then(|item_history| item_history.encode(&mut entry))
        .map_err(|_| Refusal::Invalid)?;
        history.push(entry);
        if let Some(tag) = row.tag {
            let pairs = row
                .tags
                .iter()
                .map(|(item_key, value)| TagPair {
                    key: item_key,
                    value,
                })
                .collect();
            let tag_history = TagHistory::new(
                resource_key(key)?,
                tag.coverage,
                tag.producer,
                tag.observed_at_ms,
                tag.last_complete_at_ms,
                pairs,
            )
            .map_err(tag_refusal)?;
            if admitted.contains(&(key.account.as_str(), key.region.as_str())) {
                tags.push(tag_history.to_bytes().map_err(|_| Refusal::Invalid)?);
            }
        }
        Ok::<(), Refusal>(())
    })?;
    Ok(Histories { history, tags })
}

fn byte_strings(items: &[Vec<u8>]) -> Result<Vec<u8>, Refusal> {
    let length = u64::try_from(items.len()).map_err(|_| Refusal::Bounds)?;
    encoded(|out| {
        out.array(length)?;
        items
            .iter()
            .try_for_each(|item| out.bytes(item).map(|_| ()))
    })
}

fn encode_records(
    records: &[&StoredRecord],
    completion: SweepCompletion,
) -> Result<Vec<u8>, Refusal> {
    let length = u64::try_from(records.len()).map_err(|_| Refusal::Bounds)?;
    encoded(|out| {
        out.array(2)?
            .bool(completion == SweepCompletion::Complete)?
            .array(length)?;
        records.iter().try_for_each(|record| {
            let key = &record.key;
            out.array(3)?
                .array(4)?
                .str(&key.account)?
                .str(&key.region)?
                .str(&key.kind)?
                .str(&key.id)?
                .bytes(&record.record)?
                .null()
                .map(|_| ())
        })
    })
}

fn sections(
    identity_bytes: Vec<u8>,
    (sweep_count, sweep): (u32, Vec<u8>),
    histories: Histories,
    record_count: u32,
    records_bytes: Vec<u8>,
) -> Result<Sections, Refusal> {
    let Histories { history, tags } = histories;
    let sections = [
        (SectionKind::Identity, 1, identity_bytes),
        (SectionKind::Sweep, sweep_count, sweep),
        (
            SectionKind::History,
            count(history.len())?,
            byte_strings(&history)?,
        ),
        (SectionKind::Tags, count(tags.len())?, byte_strings(&tags)?),
        (
            SectionKind::Edges,
            0,
            ReferenceSection::new(Vec::new())
                .and_then(|edges| edges.encode_to_vec())
                .map_err(|_| Refusal::Invalid)?,
        ),
        (
            SectionKind::Authority,
            0,
            AuthoritySnapshot {
                resource_count: 0,
                scopes: Vec::new(),
                parent_links: Vec::new(),
                retirement_members: Vec::new(),
            }
            .encode()
            .map_err(|_| Refusal::Invalid)?,
        ),
        (SectionKind::Records, record_count, records_bytes),
    ];
    if sections.iter().any(|(_, _, bytes)| {
        !u64::try_from(bytes.len()).is_ok_and(|length| length <= MAX_SECTION_BYTES)
    }) {
        return Err(Refusal::Bounds);
    }
    Ok(sections)
}

pub(crate) fn build(
    read: &Read,
    identity: &SnapshotIdentity<'_>,
    started_ms: i64,
    finished_ms: i64,
) -> Result<Sections, Refusal> {
    let records = sorted_by_key(&read.records, |record| &record.key)?;
    let rows = sorted_by_key(&read.rows, |row| &row.key)?;
    if records.len() != rows.len()
        || records
            .iter()
            .zip(&rows)
            .any(|(record, row)| record.key != row.key)
    {
        return Err(Refusal::Invalid);
    }
    let folded = fold_coverage(&read.scopes);
    let (admitted, completion) = admitted_scopes(&folded);
    let sweep = sweep_section(
        &folded,
        completion,
        started_ms,
        finished_ms,
        identity.partition,
    )?;

    let identity_bytes = encoded(|out| {
        let partition = match identity.partition {
            Partition::Aws => 0,
            Partition::AwsCn => 1,
            Partition::AwsUsGov => 2,
        };
        out.array(3)?
            .u8(1)?
            .u8(partition)?
            .bytes(identity.catalog_digest)?;
        Ok(())
    })?;

    let histories = encode_histories(&records, &rows, &admitted)?;
    let records_bytes = encode_records(&records, completion)?;
    sections(
        identity_bytes,
        sweep,
        histories,
        count(records.len())?,
        records_bytes,
    )
}

fn directory_at(sections: &Sections, directory_length: u64) -> Result<Vec<u8>, Refusal> {
    let mut offset = directory_length;
    let mut frames = Vec::new();
    for (kind, count, bytes) in sections {
        let length = u64::try_from(bytes.len()).map_err(|_| Refusal::Bounds)?;
        frames.push(SectionFrame {
            kind: *kind,
            version: 1,
            codec: SectionCodec::Cbor,
            count: *count,
            offset,
            length,
            digest: Sha256::digest(bytes).into(),
        });
        offset = offset.checked_add(length).ok_or(Refusal::Bounds)?;
    }
    if offset > MAX_FILE_BYTES {
        return Err(Refusal::Bounds);
    }
    SectionDirectory::build(REQUIRED_SECTIONS, frames, offset)
        .and_then(|directory| directory.encode())
        .map_err(|_| Refusal::Seal)
}

pub(crate) fn seal(sections: &Sections) -> Result<(Vec<u8>, usize), Refusal> {
    let mut directory = Vec::new();
    let fixed = fixed_point(SEAL_START, MAX_SEAL_ITERATIONS, |guess| {
        directory = directory_at(sections, guess)?;
        u64::try_from(directory.len()).map_err(|_| Refusal::Seal)
    })?;
    if fixed.is_none() {
        return Err(Refusal::Seal);
    }
    let directory_length = directory.len();
    let mut stream = directory;
    for (_, _, bytes) in sections {
        stream
            .try_reserve(bytes.len())
            .map_err(|_| Refusal::Bounds)?;
        stream.extend_from_slice(bytes);
    }
    Ok((stream, directory_length))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub bytes: Vec<u8>,
    pub directory_length: usize,
    pub digest: [u8; 32],
    pub finished_ms: i64,
}

impl Candidate {
    pub(crate) fn file_name(&self) -> String {
        format!(
            "{:019}-{}.snap",
            self.finished_ms,
            base16ct::lower::encode_string(&self.digest)
        )
    }
}

pub(crate) fn candidate(
    read: &Read,
    catalog: &[u8],
    identity: &SnapshotIdentity<'_>,
    started_ms: i64,
    finished_ms: i64,
) -> Result<Candidate, Refusal> {
    if let Some(refusal) = first_refusal(checks(read, catalog, started_ms, finished_ms)) {
        return Err(refusal);
    }
    let sections = build(read, identity, started_ms, finished_ms)?;
    let (bytes, directory_length) = seal(&sections)?;
    snap::open(identity, &bytes).map_err(|_| Refusal::Invalid)?;
    let digest = Sha256::digest(&bytes).into();
    Ok(Candidate {
        bytes,
        directory_length,
        digest,
        finished_ms,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LatestFile {
    pub started_ms: i64,
    pub finished_ms: i64,
    pub digest: [u8; 32],
}

pub(crate) fn restates_latest(
    read: &Read,
    catalog: &[u8],
    identity: &SnapshotIdentity<'_>,
    latest: &[LatestFile],
) -> bool {
    !latest.is_empty()
        && latest.iter().all(|file| {
            candidate(read, catalog, identity, file.started_ms, file.finished_ms)
                .is_ok_and(|rebuilt| rebuilt.digest == file.digest)
        })
}

pub(crate) fn admission(
    listing: Option<Listing>,
    restates_latest: bool,
    finished_ms: i64,
    length: u64,
) -> Decision {
    let limits = decision::Limits {
        files: MAX_HISTORY_SNAPSHOTS,
        bytes: MAX_HISTORY_INPUT_BYTES,
    };
    decision::admission(listing, restates_latest, finished_ms, length, limits)
}

pub(crate) fn admitted(decision: Decision) -> Admission<Refusal> {
    match decision {
        Decision::Publish => Admission::Publish,
        Decision::Unchanged => Admission::Unchanged,
        Decision::Refuse(refusal) => Admission::Refuse(refusal),
    }
}

pub(crate) fn latest_file(snapshot: &snap::Snapshot<'_>, bytes: &[u8]) -> Option<LatestFile> {
    let sweep = SweepSnapshot::decode(snapshot.section(SectionKind::Sweep)?.bytes).ok()?;
    Some(LatestFile {
        started_ms: sweep.identity().started_at().value(),
        finished_ms: snapshot.finished_at_ms(),
        digest: Sha256::digest(bytes).into(),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Published(String),
    Unchanged,
    Refused(Refusal),
    Busy,
}

pub(crate) fn report(outcome: Outcome) -> (String, std::process::ExitCode) {
    match outcome {
        Outcome::Published(name) => (
            format!("published {name}\n"),
            std::process::ExitCode::SUCCESS,
        ),
        Outcome::Unchanged => ("unchanged\n".to_owned(), std::process::ExitCode::SUCCESS),
        Outcome::Refused(refusal) => (
            format!("refused {}\n", refusal.as_str()),
            std::process::ExitCode::from(3),
        ),
        Outcome::Busy => ("busy\n".to_owned(), std::process::ExitCode::from(4)),
    }
}
