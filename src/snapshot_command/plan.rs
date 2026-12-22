//! Pure decisions of `aws-inventory snapshot`, the `Refusal`, `Build`, `Seal`
//! and `Admission` steps of `specs/tla/snapshot_writer/SnapshotWriter.tla`.
//! Nothing here reads a clock, a database or the file system.

use inventory_assessment::history::h05::{MAX_HISTORY_INPUT_BYTES, MAX_HISTORY_SNAPSHOTS};
use inventory_assessment::snapshot::{
    SnapshotIdentity,
    s01::{MAX_FILE_BYTES, SectionCodec, SectionDirectory, SectionFrame, SectionKind},
    s02::{
        ScopeCoverage, SweepCodecError, SweepCompletion, SweepIdentity, SweepIdentityInput,
        SweepMode, SweepSnapshot,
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

#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

pub(crate) use inventory_assessment::snapshot::s01::MAX_SECTION_BYTES;
/// q01 and s06 resource bound; the record scan asks for no more.
pub(crate) const MAX_RESOURCES: u32 = MAX_RESOURCE_COUNT;
/// Seal fixed-point iteration cap (`MaxSealIter` in the model).
pub(crate) const MAX_SEAL_ITERATIONS: usize = 16;
/// First directory-length guess: above any encoded directory (8 frames of at
/// most 113 bytes), so every guess the loop tries is at least its own length.
const SEAL_START: u64 = 4096;
/// `Identity`..`Records`, the profile q06 needs.
const REQUIRED_SECTIONS: u8 = 0x7f;
/// Constant, so equal stored data gives equal file content.
const SWEEP_ID: &str = "aws-inventory-snapshot";
const PROVENANCE: &str = "postgres";
const TAG_SOURCE: TagSource = TagSource::Inline;

/// Why a run wrote nothing. Every variant is a reason the model names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum Refusal {
    Catalog,
    Clock,
    Bounds,
    Future,
    Seal,
    Invalid,
    HistoryInvalid,
    Stale,
    Count,
    Budget,
}

impl Refusal {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Catalog => "catalog",
            Self::Clock => "clock",
            Self::Bounds => "bounds",
            Self::Future => "future",
            Self::Seal => "seal",
            Self::Invalid => "invalid",
            Self::HistoryInvalid => "history_invalid",
            Self::Stale => "stale",
            Self::Count => "count",
            Self::Budget => "budget",
        }
    }
}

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

/// Everything one read transaction returned.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Read {
    pub catalog: Option<Vec<u8>>,
    pub records: Vec<StoredRecord>,
    pub rows: Vec<StoredRow>,
    pub rows_truncated: bool,
    pub scopes: Vec<StoredScope>,
    pub scopes_total: u64,
}

/// The inputs of `plan::refusal`, reduced to what the decision needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) struct Checks {
    pub catalog_matches: bool,
    pub started_ms: i64,
    pub finished_ms: i64,
    pub over_bounds: bool,
    pub latest_stored_ms: Option<i64>,
}

/// `Refusal` in the model: the first failing check wins.
pub(crate) fn first_refusal(checks: Checks) -> Option<Refusal> {
    if !checks.catalog_matches {
        Some(Refusal::Catalog)
    } else if checks.started_ms < 0 || checks.started_ms > checks.finished_ms {
        Some(Refusal::Clock)
    } else if checks.over_bounds {
        Some(Refusal::Bounds)
    } else if checks
        .latest_stored_ms
        .is_some_and(|stored| stored > checks.finished_ms)
    {
        Some(Refusal::Future)
    } else {
        None
    }
}

pub(crate) fn checks(read: &Read, catalog: &[u8], started_ms: i64, finished_ms: i64) -> Checks {
    let max_resources = usize::try_from(MAX_RESOURCE_COUNT).unwrap_or(usize::MAX);
    let listed = u64::try_from(read.scopes.len()).unwrap_or(u64::MAX);
    Checks {
        catalog_matches: read.catalog.as_deref() == Some(catalog),
        started_ms,
        finished_ms,
        over_bounds: read.records.len() > max_resources
            || read.rows.len() > max_resources
            || read.rows_truncated
            || read.scopes.is_empty()
            || read.scopes_total != listed,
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

/// Sorts by `(account, region, kind, id)` byte order, the order q01 and s05
/// require; PostgreSQL returns records kind by kind. Equal keys are invalid.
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

/// q01 marks a row verified only when the history hash covers the whole
/// record, so the stored (catalog-exclusion) hash is never reused.
pub(crate) fn verified_hash(record: &[u8]) -> Result<[u8; 32], Refusal> {
    let record = Record::from_bytes(record.to_vec()).map_err(|_| Refusal::Invalid)?;
    let hash = record
        .content_hash(&Exclusions::none())
        .map_err(|_| Refusal::Invalid)?;
    Ok(*hash.as_bytes())
}

/// One stored scope key per row; parent-scoped keys repeat the 4-tuple.
pub(crate) fn fold_outcome(left: ScopeOutcome, right: ScopeOutcome) -> ScopeOutcome {
    if left == right {
        left
    } else {
        ScopeOutcome::Partial
    }
}

type ScopeTuple<'a> = (&'a str, &'a str, &'a str, &'a str);

/// Coverage per `(account, region, service, operation)`: Complete only when
/// every stored key of the tuple is.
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

/// `snap.rs` admits a tag history only when its account/region has every
/// service x operation of the sweep, all Complete.
pub(crate) fn scope_admitted(found: usize, all_complete: bool, product: Option<usize>) -> bool {
    all_complete && found > 0 && product == Some(found)
}

/// The account/region pairs whose tags may be written, and the honest
/// `SweepCompletion`.
pub(crate) fn admitted_scopes<'a>(
    folded: &BTreeMap<ScopeTuple<'a>, ScopeOutcome>,
) -> (BTreeSet<(&'a str, &'a str)>, SweepCompletion) {
    let axis = |pick: fn(&ScopeTuple<'a>) -> &'a str| {
        folded.keys().map(pick).collect::<BTreeSet<_>>().len()
    };
    let per_scope = axis(|tuple| tuple.2).checked_mul(axis(|tuple| tuple.3));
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
        _ => Refusal::Invalid,
    };
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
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

/// `Build` in the model: section payloads in directory order.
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
    let (sweep_count, sweep) = sweep_section(&folded, completion, started_ms, finished_ms)?;

    let identity_bytes = encoded(|out| {
        out.array(3)?.u8(1)?.u8(0)?.bytes(identity.catalog_digest)?;
        Ok(())
    })?;

    let mut history = Vec::new();
    history
        .try_reserve_exact(records.len())
        .map_err(|_| Refusal::Bounds)?;
    let mut tags = Vec::new();
    for (record, row) in records.iter().zip(&rows) {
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
        .and_then(|history| history.encode(&mut entry))
        .map_err(|_| Refusal::Invalid)?;
        history.push(entry);
        if let Some(tag) = row.tag {
            let pairs = row
                .tags
                .iter()
                .map(|(key, value)| TagPair { key, value })
                .collect();
            let tag_history = TagHistory::new(
                resource_key(key)?,
                tag.coverage,
                TAG_SOURCE,
                tag.observed_at_ms,
                tag.last_complete_at_ms,
                pairs,
            )
            .map_err(|error| match error {
                TagCodecError::TooManyTags => Refusal::Bounds,
                _ => Refusal::Invalid,
            })?;
            if admitted.contains(&(key.account.as_str(), key.region.as_str())) {
                tags.push(tag_history.to_bytes().map_err(|_| Refusal::Invalid)?);
            }
        }
    }
    let byte_strings = |items: &[Vec<u8>]| {
        encoded(|out| {
            out.array(u64::try_from(items.len()).unwrap_or(u64::MAX))?;
            items
                .iter()
                .try_for_each(|item| out.bytes(item).map(|_| ()))
        })
    };
    let records_bytes = encoded(|out| {
        out.array(2)?
            .bool(completion == SweepCompletion::Complete)?
            .array(u64::try_from(records.len()).unwrap_or(u64::MAX))?;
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
    })?;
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
        (SectionKind::Records, count(records.len())?, records_bytes),
    ];
    if sections.iter().any(|(_, _, bytes)| {
        !u64::try_from(bytes.len()).is_ok_and(|length| length <= MAX_SECTION_BYTES)
    }) {
        return Err(Refusal::Bounds);
    }
    Ok(sections)
}

/// `SealStep` in the model: iterate the directory length until encoding the
/// directory for a guess gives back that guess, at most `max` encodings.
pub(crate) fn fixed_point<E>(
    start: u64,
    max: usize,
    mut encode: impl FnMut(u64) -> Result<u64, E>,
) -> Result<Option<u64>, E> {
    let mut guess = start;
    for _ in 0..max {
        let next = encode(guess)?;
        if next == guess {
            return Ok(Some(guess));
        }
        guess = next;
    }
    Ok(None)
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

/// The sealed file and its directory length.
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

/// A sealed file that `snap::open` accepts under the reader's identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub bytes: Vec<u8>,
    pub directory_length: usize,
    pub digest: [u8; 32],
    pub finished_ms: i64,
}

impl Candidate {
    /// `<finished_at_ms, zero-padded>-<sha256 hex>.snap`: the name is the content.
    pub(crate) fn file_name(&self) -> String {
        format!(
            "{:019}-{}.snap",
            self.finished_ms,
            base16ct::lower::encode_string(&self.digest)
        )
    }
}

/// Refusal, build, seal and `Validate`: everything before the lock.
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

/// A file the reader selects for an as-of time after every sweep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LatestFile {
    pub started_ms: i64,
    pub finished_ms: i64,
    pub digest: [u8; 32],
}

/// Rule 2: every latest file has our content apart from the sweep times,
/// decided by rebuilding with its two times and comparing digests.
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

/// What `HistoryIndex::build` accepted on the locked listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) struct Listing {
    pub files: usize,
    pub bytes: u64,
    pub latest_finished_ms: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Publish,
    Unchanged,
    Refuse(Refusal),
}

/// `Admission` in the model, in its order; `None` is a listing the reader
/// rejects.
pub(crate) fn admission(
    listing: Option<Listing>,
    restates_latest: bool,
    finished_ms: i64,
    length: u64,
) -> Decision {
    let Some(listing) = listing else {
        return Decision::Refuse(Refusal::HistoryInvalid);
    };
    if restates_latest && listing.latest_finished_ms.is_some() {
        Decision::Unchanged
    } else if listing
        .latest_finished_ms
        .is_some_and(|latest| latest >= finished_ms)
    {
        Decision::Refuse(Refusal::Stale)
    } else if listing
        .files
        .checked_add(1)
        .is_none_or(|files| files > MAX_HISTORY_SNAPSHOTS)
    {
        Decision::Refuse(Refusal::Count)
    } else if listing
        .bytes
        .checked_add(length)
        .is_none_or(|bytes| bytes > MAX_HISTORY_INPUT_BYTES)
    {
        Decision::Refuse(Refusal::Budget)
    } else {
        Decision::Publish
    }
}

/// The decision as `publish_new` takes it.
pub(crate) fn admitted(decision: Decision) -> Admission<Refusal> {
    match decision {
        Decision::Publish => Admission::Publish,
        Decision::Unchanged => Admission::Unchanged,
        Decision::Refuse(refusal) => Admission::Refuse(refusal),
    }
}

/// The sweep times and digest of a file `HistoryIndex` accepted.
pub(crate) fn latest_file(snapshot: &snap::Snapshot<'_>, bytes: &[u8]) -> Option<LatestFile> {
    let sweep = SweepSnapshot::decode(snapshot.section(SectionKind::Sweep)?.bytes).ok()?;
    Some(LatestFile {
        started_ms: sweep.identity().started_at().value(),
        finished_ms: snapshot.finished_at_ms(),
        digest: Sha256::digest(bytes).into(),
    })
}

/// How a run ended, as the one line the command prints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Published(String),
    Unchanged,
    Refused(Refusal),
    Busy,
}

/// Exit 0 only when DIR holds a durable file with our content.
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
