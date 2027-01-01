#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

macro_rules! check {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err("check failed".into());
        }
    };
}

macro_rules! check_eq {
    ($left:expr, $right:expr $(,)?) => {
        match (&$left, &$right) {
            (left, right) if left == right => {}
            (left, right) => {
                return Err(format!("expected {right:?}, got {left:?}").into());
            }
        }
    };
}

macro_rules! check_ne {
    ($left:expr, $right:expr $(,)?) => {
        match (&$left, &$right) {
            (left, right) if left != right => {}
            (left, _) => {
                return Err(format!("values unexpectedly equal: {left:?}").into());
            }
        }
    };
}

#[path = "ais17/consumer.rs"]
mod consumer;
#[path = "ais17/fixture.rs"]
mod fixture;
#[path = "ais17/mismatch.rs"]
mod mismatch;
#[path = "ais17/scope.rs"]
mod scope;
#[path = "ais17/sweep.rs"]
mod sweep;
#[allow(dead_code)]
#[path = "ais10/fixture.rs"]
mod writer_fixture;

use fixture::{TestResult, history, resource};
use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s04::{TagHistory, TagPair};
use inventory_assessment::snapshot::s05::ReferenceSection;
use inventory_assessment::snapshot::s06::AuthoritySnapshot;
use inventory_assessment::snapshot::s07::FrameValidationError;
use inventory_assessment::snapshot::snap::{Snapshot, SnapshotError, open};
use inventory_assessment::snapshot::{
    SnapshotIdentity,
    s17::{SweepTagHistory, TagReconcileError, TagReconciliation},
};
use inventory_core::inventory::{
    AccountId, EpochMillis, Kind, Observation, OperationId, Region, ResourceId, ResourceKey,
    ScopeKey, ScopeOutcome, ServiceId, Tag, TagCoverage, TagObservation, TagSource,
};
use inventory_core::record::Exclusions;
use inventory_engine::inventory::{
    DatabaseUrl, PageCommit, PgStore, PgWriteConfig, SweepId, WorkSpec,
};
use inventory_fleet_core::Partition;
use inventory_harness::postgres::{TestDatabase, admin_url};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

fn encoded_record_list(records: &[Vec<u8>]) -> TestResult<Vec<u8>> {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder.array(u64::try_from(records.len())?)?;
    for record in records {
        encoder.bytes(record)?;
    }
    Ok(encoder.into_writer())
}

async fn fixture_store() -> TestResult<(TestDatabase, PgStore, Vec<u8>)> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let (registry, catalog) = writer_fixture::catalog::registry(2, None)?;
    let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
    Ok((database, store, catalog))
}

fn page_observation(resource: ResourceKey, at_ms: i64) -> TestResult<Observation> {
    let record = writer_fixture::record_with_padding(resource.id.as_str(), at_ms, 0)?;
    Ok(Observation::new(
        resource,
        record,
        &Exclusions::none(),
        None,
    )?)
}

async fn page_commit(
    store: &PgStore,
    resource: ResourceKey,
    sweep: &str,
    at_ms: i64,
    tags: Vec<TagObservation>,
) -> TestResult<PageCommit> {
    let scope = ScopeKey::new(
        resource.account.clone(),
        resource.region.clone(),
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?;
    let sweep_id = SweepId::new(sweep.to_owned())?;
    store
        .create_sweep_manifest(&sweep_id, resource.account.as_str())
        .await?;
    store
        .seed_works(&[WorkSpec::new(sweep_id.clone(), scope, None, Vec::new())?])
        .await?;
    let lease = store
        .claim(&sweep_id, at_ms.saturating_sub(1), 10_000)
        .await?
        .ok_or("missing page lease")?;
    page_commit_from_lease(lease, resource, at_ms, tags)
}

fn page_commit_from_lease(
    lease: inventory_engine::inventory::WorkLease,
    resource: ResourceKey,
    at_ms: i64,
    tags: Vec<TagObservation>,
) -> TestResult<PageCommit> {
    let observation = page_observation(resource, at_ms)?;
    Ok(PageCommit {
        lease,
        observations: vec![observation],
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags,
        next_token: None,
        continuation_digest: None,
        children: Vec::new(),
        done: true,
        observed_at_ms: at_ms,
    })
}

fn persisted_resource() -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Example::Kind0")?,
        id: ResourceId::parse("persisted-resource")?,
    })
}

fn tag_observation(
    resource: ResourceKey,
    source: TagSource,
    coverage: TagCoverage,
    tags: &[(&str, &str)],
) -> TestResult<TagObservation> {
    let inner_tags = tags
        .iter()
        .map(|&(key, value)| Tag::new(key, value))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(match source {
        TagSource::Inline => TagObservation::new(resource, coverage, inner_tags)?,
        TagSource::Dedicated => TagObservation::dedicated(resource, coverage, inner_tags)?,
    })
}

async fn durable_tags(pool: &PgPool, resource: &ResourceKey) -> TestResult<Vec<(String, String)>> {
    Ok(sqlx::query_as(
        "SELECT tag_key,tag_value FROM inventory.tags WHERE account=$1 AND region=$2 AND kind=$3 AND id=$4 ORDER BY tag_key",
    )
    .bind(resource.account.as_str())
    .bind(resource.region.as_str())
    .bind(resource.kind.as_str())
    .bind(resource.id.as_str())
    .fetch_all(pool)
    .await?)
}

async fn durable_coverage(
    pool: &PgPool,
    resource: &ResourceKey,
) -> TestResult<(String, String, String)> {
    Ok(sqlx::query_as(
        "SELECT coverage,dedicated_coverage,dedicated_sweep FROM inventory.tag_observations WHERE account=$1 AND region=$2 AND kind=$3 AND id=$4",
    )
    .bind(resource.account.as_str())
    .bind(resource.region.as_str())
    .bind(resource.kind.as_str())
    .bind(resource.id.as_str())
    .fetch_one(pool)
    .await?)
}

fn snapshot_evidence<'a>(file: &'a [u8]) -> TestResult<Vec<SweepTagHistory<'a>>> {
    let snapshot = read_snapshot(file)?;
    let evidence = snapshot
        .tag_histories_with_sweep()?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(evidence)
}

fn snapshot_file(
    resource: &ResourceKey,
    source: TagSource,
    observed_at_ms: i64,
    sweep_id: &str,
    tags: &[(&str, &str)],
) -> TestResult<Vec<u8>> {
    snapshot_file_for_scope(
        resource,
        source,
        observed_at_ms,
        sweep_id,
        tags,
        "ec2",
        "DescribeInstances",
    )
}

fn snapshot_file_for_scope(
    resource: &ResourceKey,
    source: TagSource,
    observed_at_ms: i64,
    sweep_id: &str,
    tags: &[(&str, &str)],
    service: &str,
    operation: &str,
) -> TestResult<Vec<u8>> {
    let history = TagHistory::new(
        resource.clone(),
        TagCoverage::Complete,
        source,
        observed_at_ms,
        Some(observed_at_ms),
        tags.iter()
            .map(|&(key, value)| TagPair { key, value })
            .collect(),
    )?;
    snapshot_file_from_histories_for_scope(&[history], sweep_id, service, operation)
}

fn snapshot_file_from_history(history: &TagHistory<'_>, sweep_id: &str) -> TestResult<Vec<u8>> {
    snapshot_file_from_histories(std::slice::from_ref(history), sweep_id)
}

fn sweep_record_with_failed_tuple(
    history: &TagHistory<'_>,
    sweep_id: &str,
    finished_at_ms: i64,
) -> TestResult<Vec<u8>> {
    let resource = history.resource();
    let account = resource.account.clone();
    let region = resource.region.clone();
    let good_service = ServiceId::parse("ec2")?;
    let good_operation = OperationId::parse("DescribeInstances")?;
    let bad_service = ServiceId::parse("s3")?;
    let bad_operation = OperationId::parse("ListBuckets")?;
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![account.clone()],
        regions: vec![region.clone()],
        services: vec![good_service.clone(), bad_service.clone()],
        operations: vec![good_operation.clone(), bad_operation.clone()],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(finished_at_ms)?,
        completion: SweepCompletion::Incomplete,
        sweep_id: ResourceId::parse(sweep_id)?,
    })?;
    Ok(SweepSnapshot::new(
        identity,
        vec![
            ScopeCoverage::new(
                account.clone(),
                region.clone(),
                good_service.clone(),
                good_operation.clone(),
                ScopeOutcome::Failed,
            ),
            ScopeCoverage::new(
                account.clone(),
                region.clone(),
                good_service.clone(),
                bad_operation.clone(),
                ScopeOutcome::Complete,
            ),
            ScopeCoverage::new(
                account.clone(),
                region.clone(),
                bad_service.clone(),
                bad_operation.clone(),
                ScopeOutcome::Complete,
            ),
            ScopeCoverage::new(
                account,
                region,
                bad_service,
                good_operation,
                ScopeOutcome::Complete,
            ),
        ],
    )?
    .to_bytes()?)
}

fn sweep_record_for_account(
    history: &TagHistory<'_>,
    sweep_id: &str,
    finished_at_ms: i64,
    account: AccountId,
) -> TestResult<Vec<u8>> {
    let resource = history.resource();
    let region = resource.region.clone();
    let service = ServiceId::parse("ec2")?;
    let operation = OperationId::parse("DescribeInstances")?;
    Ok(SweepSnapshot::new(
        SweepIdentity::new(SweepIdentityInput {
            partition: Partition::Aws,
            accounts: vec![account.clone()],
            regions: vec![region.clone()],
            services: vec![service.clone()],
            operations: vec![operation.clone()],
            mode: SweepMode::Full,
            started_at: EpochMillis::new(0)?,
            finished_at: EpochMillis::new(finished_at_ms)?,
            completion: SweepCompletion::Complete,
            sweep_id: ResourceId::parse(sweep_id)?,
        })?,
        vec![ScopeCoverage::new(
            account,
            region,
            service,
            operation,
            ScopeOutcome::Complete,
        )],
    )?
    .to_bytes()?)
}

fn sweep_record_for_scope(
    history: &TagHistory<'_>,
    sweep_id: &str,
    finished_at_ms: i64,
    service: &str,
    operation: &str,
) -> TestResult<Vec<u8>> {
    sweep_record_with_outcome(
        history,
        sweep_id,
        finished_at_ms,
        service,
        operation,
        ScopeOutcome::Complete,
        SweepCompletion::Complete,
    )
}

fn sweep_record_with_outcome(
    history: &TagHistory<'_>,
    sweep_id: &str,
    finished_at_ms: i64,
    service: &str,
    operation: &str,
    outcome: ScopeOutcome,
    completion: SweepCompletion,
) -> TestResult<Vec<u8>> {
    let resource = history.resource();
    Ok(SweepSnapshot::new(
        SweepIdentity::new(SweepIdentityInput {
            partition: Partition::Aws,
            accounts: vec![resource.account.clone()],
            regions: vec![resource.region.clone()],
            services: vec![ServiceId::parse(service)?],
            operations: vec![OperationId::parse(operation)?],
            mode: SweepMode::Full,
            started_at: EpochMillis::new(0)?,
            finished_at: EpochMillis::new(finished_at_ms)?,
            completion,
            sweep_id: ResourceId::parse(sweep_id)?,
        })?,
        vec![ScopeCoverage::new(
            resource.account.clone(),
            resource.region.clone(),
            ServiceId::parse(service)?,
            OperationId::parse(operation)?,
            outcome,
        )],
    )?
    .to_bytes()?)
}

fn snapshot_file_from_histories(
    histories: &[TagHistory<'_>],
    sweep_id: &str,
) -> TestResult<Vec<u8>> {
    snapshot_file_from_histories_for_scope(histories, sweep_id, "ec2", "DescribeInstances")
}

fn snapshot_file_from_histories_for_scope(
    histories: &[TagHistory<'_>],
    sweep_id: &str,
    service: &str,
    operation: &str,
) -> TestResult<Vec<u8>> {
    let first_history = histories.first().ok_or("snapshot needs tag history")?;
    let finished_at_ms = histories
        .iter()
        .map(TagHistory::observed_at_ms)
        .max()
        .ok_or("snapshot needs tag history")?;
    let sweep =
        sweep_record_for_scope(first_history, sweep_id, finished_at_ms, service, operation)?;
    snapshot_file_with_sweep(histories, sweep)
}

fn snapshot_file_with_sweep(histories: &[TagHistory<'_>], sweep: Vec<u8>) -> TestResult<Vec<u8>> {
    let history_records = histories
        .iter()
        .map(TagHistory::to_bytes)
        .collect::<Result<Vec<_>, _>>()?;
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(&[0x41; 32])?;
    let edges = ReferenceSection::new(Vec::new())?.encode_to_vec()?;
    let authority = AuthoritySnapshot {
        resource_count: 0,
        scopes: Vec::new(),
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    }
    .encode()?;
    let sweep_count = u64::try_from(SweepSnapshot::decode(&sweep)?.coverage().len())?;
    seal_snapshot(
        vec![
            identity,
            sweep,
            encoded_record_list(&[])?,
            encoded_record_list(&history_records)?,
            edges,
            authority,
        ],
        u64::try_from(histories.len())?,
        sweep_count,
    )
}

fn seal_snapshot(payloads: Vec<Vec<u8>>, tag_count: u64, sweep_count: u64) -> TestResult<Vec<u8>> {
    let kinds = [
        SectionKind::Identity,
        SectionKind::Sweep,
        SectionKind::History,
        SectionKind::Tags,
        SectionKind::Edges,
        SectionKind::Authority,
    ];
    let counts = [1, sweep_count, 0, tag_count, 0, 0];
    let mut directory_length = 4096_u64;
    for _ in 0..8 {
        let mut offset = directory_length;
        let mut frames = Vec::new();
        for ((kind, count), payload) in kinds.iter().zip(counts).zip(&payloads) {
            let length = u64::try_from(payload.len())?;
            frames.push(SectionFrame {
                kind: *kind,
                version: 1,
                codec: SectionCodec::Cbor,
                count: u32::try_from(count)?,
                offset,
                length,
                digest: Sha256::digest(payload).into(),
            });
            offset = offset
                .checked_add(length)
                .ok_or("snapshot fixture length overflow")?;
        }
        let directory = SectionDirectory::build(0x3f, frames, offset)?;
        let mut file = directory.encode()?;
        let encoded_length = u64::try_from(file.len())?;
        if encoded_length == directory_length {
            for payload in &payloads {
                file.extend_from_slice(payload);
            }
            return Ok(file);
        }
        directory_length = encoded_length;
    }
    Err("snapshot fixture directory did not converge".into())
}

fn sweep_history<'a>(snapshot: &Snapshot<'a>) -> TestResult<SweepTagHistory<'a>> {
    let mut histories = snapshot.tag_histories_with_sweep()?;
    histories
        .next()
        .ok_or_else(|| std::io::Error::other("snapshot needs tag history"))?
        .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) })
}

fn reconcile_local_tags(
    listing: &TagHistory<'_>,
    dedicated: Option<&TagHistory<'_>>,
) -> Result<TagReconciliation, TagReconcileError> {
    let listing_file = snapshot_file_from_history(listing, "sweep-current")
        .map_err(|_| TagReconcileError::InvalidHistory)?;
    let listing_snapshot =
        read_snapshot(&listing_file).map_err(|_| TagReconcileError::InvalidHistory)?;
    let next_listing =
        sweep_history(&listing_snapshot).map_err(|_| TagReconcileError::InvalidHistory)?;
    let dedicated_file = dedicated
        .map(|history| snapshot_file_from_history(history, "sweep-current"))
        .transpose()
        .map_err(|_| TagReconcileError::InvalidHistory)?;
    let dedicated_snapshot = dedicated_file
        .as_deref()
        .map(read_snapshot)
        .transpose()
        .map_err(|_| TagReconcileError::InvalidHistory)?;
    let next_dedicated = dedicated_snapshot
        .as_ref()
        .map(sweep_history)
        .transpose()
        .map_err(|_| TagReconcileError::InvalidHistory)?;
    listing_snapshot.reconcile_tag_histories(&next_listing, next_dedicated.as_ref())
}

fn reconcile_snapshot_pair(
    listing: &TagHistory<'_>,
    dedicated: &TagHistory<'_>,
) -> Result<TagReconciliation, TagReconcileError> {
    reconcile_snapshot_pair_in_sweeps(listing, "sweep-current", dedicated, "sweep-current")
}

fn reconcile_snapshot_pair_in_sweeps(
    listing: &TagHistory<'_>,
    listing_sweep: &str,
    dedicated: &TagHistory<'_>,
    dedicated_sweep: &str,
) -> Result<TagReconciliation, TagReconcileError> {
    let listing_file = snapshot_file_from_history(listing, listing_sweep)
        .map_err(|_| TagReconcileError::InvalidHistory)?;
    let dedicated_file = snapshot_file_from_history(dedicated, dedicated_sweep)
        .map_err(|_| TagReconcileError::InvalidHistory)?;
    let snapshot = read_snapshot(&listing_file).map_err(|_| TagReconcileError::InvalidHistory)?;
    let dedicated_snapshot =
        read_snapshot(&dedicated_file).map_err(|_| TagReconcileError::InvalidHistory)?;
    let resolved_listing =
        sweep_history(&snapshot).map_err(|_| TagReconcileError::InvalidHistory)?;
    let next_dedicated =
        sweep_history(&dedicated_snapshot).map_err(|_| TagReconcileError::InvalidHistory)?;
    snapshot.reconcile_tag_histories(&resolved_listing, Some(&next_dedicated))
}
fn read_snapshot<'a>(file: &'a [u8]) -> Result<Snapshot<'a>, SnapshotError> {
    let digest = [0x41; 32];
    Ok(open(
        &SnapshotIdentity {
            partition: Partition::Aws,
            catalog_digest: &digest,
        },
        file,
    )?)
}
fn assert_observation_identity(
    observation: &TagObservation,
    expected_resource: &ResourceKey,
    source: TagSource,
) {
    let actual_resource = observation.resource();
    assert_eq!(&actual_resource.account, &expected_resource.account);
    assert_eq!(&actual_resource.region, &expected_resource.region);
    assert_eq!(&actual_resource.kind, &expected_resource.kind);
    assert_eq!(&actual_resource.id, &expected_resource.id);
    assert_eq!(observation.source(), source);
}

fn assert_published(
    result: &TagReconciliation,
    expected_resource: &ResourceKey,
    source: TagSource,
    expected: &[(&str, &str)],
) -> TestResult {
    let TagReconciliation::Published(observation) = result else {
        return Err("tag observation was not published".into());
    };
    assert_observation_identity(observation, expected_resource, source);
    assert_eq!(observation.coverage(), TagCoverage::Complete);
    assert_tags(observation, expected)
}

fn assert_denied(
    result: &TagReconciliation,
    expected_resource: &ResourceKey,
    source: TagSource,
    coverage: TagCoverage,
    expected: Option<&[(&str, &str)]>,
) -> TestResult {
    let TagReconciliation::Denied(observation) = result else {
        return Err("tag observation was not denied".into());
    };
    assert_observation_identity(observation, expected_resource, source);
    assert_eq!(observation.coverage(), coverage);
    match expected {
        Some(present_expected) => assert_tags(observation, present_expected),
        None => {
            assert!(observation.tags().is_empty());
            Ok(())
        }
    }
}

fn assert_tags(observation: &TagObservation, expected: &[(&str, &str)]) -> TestResult {
    let tags = observation.tags();
    assert_eq!(tags.len(), expected.len());
    for &(key, value) in expected {
        let expected_count = expected
            .iter()
            .filter(|candidate| candidate.0 == key && candidate.1 == value)
            .count();
        let actual_count = tags
            .iter()
            .filter(|tag| tag.key() == key && tag.value() == value)
            .count();
        assert_eq!(actual_count, expected_count, "tag ({key}, {value})");
    }
    Ok(())
}

fn assert_preserved(
    result: &TagReconciliation,
    expected_resource: &ResourceKey,
    source: TagSource,
    coverage: TagCoverage,
    expected: &[(&str, &str)],
) -> TestResult {
    let TagReconciliation::Preserved(observation) = result else {
        return Err("tag observation was not preserved".into());
    };
    assert_observation_identity(observation, expected_resource, source);
    assert_eq!(observation.coverage(), coverage);
    assert_tags(observation, expected)
}

#[test]
fn partial_dedicated_observation_preserves_complete_listing() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        10,
        Some(10),
        &[("team", "known"), ("legacy", "keep")],
    )?;
    let partial = history(
        &resource,
        TagCoverage::Partial,
        TagSource::Dedicated,
        11,
        Some(10),
        &[("team", "unverified")],
    )?;

    let result = reconcile_local_tags(&listing, Some(&partial))?;
    assert_preserved(
        &result,
        &resource,
        TagSource::Inline,
        TagCoverage::Complete,
        &[("team", "known"), ("legacy", "keep")],
    )
}

#[test]
fn snapshot_public_boundary_rejects_same_time_foreign_sweep_evidence() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        30,
        Some(30),
        &[("team", "listing")],
    )?;
    let dedicated = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        30,
        Some(30),
        &[("team", "older")],
    )?;
    let current_file = snapshot_file_from_history(&listing, "snapshot-current")?;
    let older_file = snapshot_file_from_history(&dedicated, "snapshot-older")?;
    let current = read_snapshot(&current_file)?;
    let older = read_snapshot(&older_file)?;
    let resolved_listing = sweep_history(&current)?;
    let resolved_dedicated = sweep_history(&older)?;
    let result = current.reconcile_tag_histories(&resolved_listing, Some(&resolved_dedicated))?;
    assert_published(
        &result,
        &resource,
        TagSource::Inline,
        &[("team", "listing")],
    )
}

#[test]
fn partial_listing_without_complete_prior_is_denied() -> TestResult {
    let resource = resource()?;
    let partial = history(
        &resource,
        TagCoverage::Partial,
        TagSource::Inline,
        10,
        Some(8),
        &[("team", "incomplete")],
    )?;

    let result = reconcile_local_tags(&partial, None)?;
    assert_denied(
        &result,
        &resource,
        TagSource::Inline,
        TagCoverage::Partial,
        Some(&[("team", "incomplete")]),
    )
}

#[test]
fn stale_failed_dedicated_history_does_not_hide_newer_listing() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        20,
        Some(20),
        &[("team", "listing-current")],
    )?;
    let stale_failure = history(
        &resource,
        TagCoverage::Failed,
        TagSource::Dedicated,
        19,
        Some(18),
        &[("team", "failed-stale")],
    )?;

    let result = reconcile_snapshot_pair_in_sweeps(
        &listing,
        "sweep-current",
        &stale_failure,
        "sweep-previous",
    )?;
    assert_published(
        &result,
        &resource,
        TagSource::Inline,
        &[("team", "listing-current")],
    )
}

#[test]
fn dedicated_precedence_uses_freshness_and_prefers_dedicated_at_equal_time() -> TestResult {
    let resource = resource()?;
    let listing_tags = [("team", "listing"), ("legacy", "stale")];
    let dedicated_tags = [("extra", "fresh"), ("team", "dedicated")];
    let listing_expected = [("legacy", "stale"), ("team", "listing")];
    let dedicated_expected = [("team", "dedicated"), ("extra", "fresh")];
    let scenarios = [
        (
            200,
            100,
            "sweep-current",
            "sweep-previous",
            TagSource::Inline,
            &listing_expected,
        ),
        (
            200,
            100,
            "sweep-current",
            "sweep-current",
            TagSource::Dedicated,
            &dedicated_expected,
        ),
        (
            100,
            100,
            "sweep-current",
            "sweep-current",
            TagSource::Dedicated,
            &dedicated_expected,
        ),
        (
            100,
            200,
            "sweep-current",
            "sweep-previous",
            TagSource::Dedicated,
            &dedicated_expected,
        ),
    ];
    let orderings = scenarios
        .iter()
        .copied()
        .chain(scenarios.iter().rev().copied());
    for (listing_at, dedicated_at, listing_sweep, dedicated_sweep, source, expected_tags) in
        orderings
    {
        let listing = history(
            &resource,
            TagCoverage::Complete,
            TagSource::Inline,
            listing_at,
            Some(listing_at),
            &listing_tags,
        )?;
        let dedicated = history(
            &resource,
            TagCoverage::Complete,
            TagSource::Dedicated,
            dedicated_at,
            Some(dedicated_at),
            &dedicated_tags,
        )?;
        let result = reconcile_snapshot_pair_in_sweeps(
            &listing,
            listing_sweep,
            &dedicated,
            dedicated_sweep,
        )?;
        assert_published(&result, &resource, source, expected_tags)?;
    }
    Ok(())
}

#[test]
fn absent_and_unobserved_detail_never_becomes_an_empty_complete_set() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        10,
        Some(10),
        &[("team", "known")],
    )?;
    let absent = reconcile_local_tags(&listing, None)?;
    assert_published(&absent, &resource, TagSource::Inline, &[("team", "known")])?;

    let unobserved = history(
        &resource,
        TagCoverage::Unobserved,
        TagSource::Dedicated,
        11,
        Some(10),
        &[],
    )?;
    let omitted_detail = reconcile_local_tags(&listing, Some(&unobserved))?;
    assert_denied(
        &omitted_detail,
        &resource,
        TagSource::Dedicated,
        TagCoverage::Unobserved,
        None,
    )?;
    Ok(())
}

#[test]
fn denial_after_publication_keeps_failed_signal_and_later_success_recovers() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        10,
        Some(10),
        &[("team", "listing"), ("legacy", "listing-stale")],
    )?;
    let valid = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        11,
        Some(11),
        &[("accepted-only", "valid"), ("team", "accepted")],
    )?;
    let accepted = reconcile_local_tags(&listing, Some(&valid))?;
    assert_published(
        &accepted,
        &resource,
        TagSource::Dedicated,
        &[("team", "accepted"), ("accepted-only", "valid")],
    )?;

    let failed = history(
        &resource,
        TagCoverage::Failed,
        TagSource::Dedicated,
        12,
        Some(11),
        &[("failed-only", "retained"), ("team", "retained")],
    )?;
    let denied = reconcile_local_tags(&listing, Some(&failed))?;
    assert_denied(
        &denied,
        &resource,
        TagSource::Dedicated,
        TagCoverage::Failed,
        Some(&[("team", "retained"), ("failed-only", "retained")]),
    )?;

    let recovered = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        13,
        Some(13),
        &[("team", "recovered")],
    )?;
    let recovery = reconcile_local_tags(&listing, Some(&recovered))?;
    assert_published(
        &recovery,
        &resource,
        TagSource::Dedicated,
        &[("team", "recovered")],
    )?;

    let reverse_recovery = reconcile_local_tags(&listing, Some(&recovered))?;
    assert_published(
        &reverse_recovery,
        &resource,
        TagSource::Dedicated,
        &[("team", "recovered")],
    )?;
    let reverse_denial = reconcile_local_tags(&listing, Some(&failed))?;
    assert_denied(
        &reverse_denial,
        &resource,
        TagSource::Dedicated,
        TagCoverage::Failed,
        Some(&[("team", "retained"), ("failed-only", "retained")]),
    )?;
    let reverse_acceptance = reconcile_local_tags(&listing, Some(&valid))?;
    assert_published(
        &reverse_acceptance,
        &resource,
        TagSource::Dedicated,
        &[("team", "accepted"), ("accepted-only", "valid")],
    )?;
    Ok(())
}

#[test]
fn complete_empty_dedicated_observation_clears_previous_tag_values() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        20,
        Some(20),
        &[("team", "old")],
    )?;
    let empty = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        21,
        Some(21),
        &[],
    )?;
    let published = reconcile_snapshot_pair(&listing, &empty)?;
    assert_published(&published, &resource, TagSource::Dedicated, &[])?;
    Ok(())
}

#[test]
fn invalid_source_histories_are_rejected_and_valid_input_recovers() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        20,
        Some(20),
        &[("team", "listing")],
    )?;
    let invalid_listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        21,
        Some(21),
        &[("team", "invalid-listing")],
    )?;
    assert_eq!(
        reconcile_local_tags(&invalid_listing, None),
        Err(TagReconcileError::InvalidListingSource),
    );

    let invalid_dedicated = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        21,
        Some(21),
        &[("team", "invalid-dedicated")],
    )?;
    assert_eq!(
        reconcile_local_tags(&listing, Some(&invalid_dedicated)),
        Err(TagReconcileError::InvalidDedicatedSource),
    );

    let dedicated = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        22,
        Some(22),
        &[("team", "recovered")],
    )?;
    let result = reconcile_local_tags(&listing, Some(&dedicated))?;
    assert_published(
        &result,
        &resource,
        TagSource::Dedicated,
        &[("team", "recovered")],
    )
}
