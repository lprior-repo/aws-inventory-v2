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

use inventory_assessment::snapshot::s19::{
    AuthorityError, ComparableAuthority, CompletedSweepEvidence, MissError, MissState, MissTracker,
    MissTransition, ResourceObservation,
};
use inventory_core::inventory::{
    AccountId, Kind, Observation, OperationId, Region, ResourceId, ResourceKey, ScopeKey,
    ScopeOutcome, ServiceId,
};
use inventory_core::record::{Exclusions, Record, Value};
use inventory_engine::inventory::{
    DatabaseUrl, PageCommit, PgStore, PgWriteConfig, SweepId, SweepPartition, SweepPlan,
    SweepSelection, SweepSelectionMode, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::PgPool;
use std::collections::BTreeMap;
use std::error::Error;
#[allow(dead_code)]
#[path = "../../engine/tests/postgres_support/mod.rs"]
mod postgres_support;

fn resource(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse(id)?,
    })
}

fn scope() -> Result<ScopeKey, Box<dyn Error>> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("s3")?,
        OperationId::parse("ListBuckets")?,
        None,
    )?)
}

fn authority(
    scope: ScopeKey,
    prefix: &str,
    generation: u64,
) -> Result<ComparableAuthority, AuthorityError> {
    ComparableAuthority::new(scope, vec![prefix.to_owned()], generation, generation)
}

fn completed<'a>(
    sweep_id: &'a str,
    sequence: u64,
    authority: &'a ComparableAuthority,
    observation: ResourceObservation,
) -> CompletedSweepEvidence<'a> {
    CompletedSweepEvidence::Authoritative {
        sweep_id,
        sequence,
        authority,
        observation,
    }
}

#[test]
fn two_distinct_comparable_complete_misses_reach_threshold_once() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let authority = authority(scope.clone(), "arn:aws:s3:::", 1)?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope)?;

    assert_eq!(
        tracker.observe(completed(
            "sweep-1",
            1,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::FirstMiss
    );
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(tracker.completed_sweeps(), 1);
    assert_eq!(tracker.last_sequence(), Some(1));
    assert_eq!(
        tracker.observe(completed(
            "sweep-1",
            1,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::Replayed
    );
    assert_eq!(tracker.completed_sweeps(), 1);
    assert_eq!(tracker.last_sequence(), Some(1));
    assert_eq!(
        tracker.observe(completed(
            "sweep-1",
            2,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::Replayed
    );
    assert_eq!(tracker.completed_sweeps(), 1);
    assert_eq!(tracker.last_sequence(), Some(1));
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(
        tracker.observe(CompletedSweepEvidence::Failed {
            sweep_id: "sweep-failed",
            sequence: 2
        })?,
        MissTransition::Ignored
    );
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(
        tracker.observe(CompletedSweepEvidence::Incomplete {
            sweep_id: "sweep-selected",
            sequence: 3
        })?,
        MissTransition::Ignored
    );
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(
        tracker.observe(completed(
            "sweep-2",
            4,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::ThresholdReached
    );
    assert_eq!(tracker.state(), MissState::Retired);
    assert_eq!(
        tracker.observe(completed(
            "sweep-3",
            5,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::AlreadyRetired
    );
    assert_eq!(tracker.state(), MissState::Retired);
    assert_eq!(tracker.completed_sweeps(), 5);
    assert_eq!(tracker.last_sequence(), Some(5));
    Ok(())
}

#[test]
fn failed_incomplete_noncomparable_and_wrong_scope_never_advance_misses()
-> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let authority = authority(scope.clone(), "arn:aws:s3:::", 1)?;
    let other_scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("s3")?,
        OperationId::parse("ListObjects")?,
        None,
    )?;
    let other_authority =
        ComparableAuthority::new(other_scope, vec!["arn:aws:s3:::".to_owned()], 1, 1)?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope)?;

    assert_eq!(
        tracker.observe(completed(
            "first",
            1,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::FirstMiss
    );
    for evidence in [
        CompletedSweepEvidence::Failed {
            sweep_id: "failed",
            sequence: 2,
        },
        CompletedSweepEvidence::Incomplete {
            sweep_id: "partial",
            sequence: 3,
        },
        CompletedSweepEvidence::NonComparable {
            sweep_id: "unknown",
            sequence: 4,
        },
        completed(
            "wrong-scope",
            5,
            &other_authority,
            ResourceObservation::Missing,
        ),
    ] {
        assert_eq!(tracker.observe(evidence)?, MissTransition::Ignored);
        assert_eq!(tracker.state(), MissState::First);
    }
    assert_eq!(
        tracker.observe(CompletedSweepEvidence::Failed {
            sweep_id: "after-fail",
            sequence: 7
        })?,
        MissTransition::Ignored
    );
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(
        tracker.observe(completed(
            "second",
            8,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::ThresholdReached
    );
    assert_eq!(tracker.state(), MissState::Retired);
    assert_eq!(tracker.last_sequence(), Some(8));
    assert_eq!(tracker.completed_sweeps(), 7);
    Ok(())
}

#[test]
fn rejected_authority_generation_prefixes_and_stale_order_do_not_age() -> Result<(), Box<dyn Error>>
{
    let scope = scope()?;
    let ordered =
        ComparableAuthority::new(scope.clone(), vec!["z".to_owned(), "a".to_owned()], 1, 1)?;
    let reordered =
        ComparableAuthority::new(scope.clone(), vec!["a".to_owned(), "z".to_owned()], 1, 1)?;
    assert_eq!(ordered, reordered);
    assert_eq!(
        ordered.selected_prefixes(),
        &["a".to_owned(), "z".to_owned()]
    );
    assert_eq!(
        ComparableAuthority::new(scope.clone(), vec!["p".to_owned()], 0, 0),
        Err(AuthorityError::Generation)
    );
    assert_eq!(
        ComparableAuthority::new(scope.clone(), vec!["p".to_owned()], 1, 2),
        Err(AuthorityError::Generation)
    );
    assert_eq!(
        ComparableAuthority::new(scope.clone(), Vec::new(), 1, 1),
        Err(AuthorityError::PrefixCount)
    );
    assert_eq!(
        ComparableAuthority::new(scope.clone(), vec!["p".to_owned(), "p".to_owned()], 1, 1),
        Err(AuthorityError::DuplicatePrefix)
    );

    let authority = authority(scope.clone(), "p", 1)?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope)?;
    assert_eq!(
        tracker.observe(completed(
            "first",
            5,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::FirstMiss
    );
    assert_eq!(
        tracker.observe(completed(
            "same-sequence",
            5,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::Replayed
    );
    assert_eq!(tracker.completed_sweeps(), 1);
    assert_eq!(tracker.last_sequence(), Some(5));
    assert_eq!(
        tracker.observe(completed(
            "stale",
            4,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::Replayed
    );
    assert_eq!(tracker.completed_sweeps(), 1);
    assert_eq!(tracker.last_sequence(), Some(5));
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(
        tracker.observe(CompletedSweepEvidence::Failed {
            sweep_id: "second-failed",
            sequence: 6
        })?,
        MissTransition::Ignored
    );
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(
        tracker.observe(completed(
            "second",
            7,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::ThresholdReached
    );
    assert_eq!(tracker.state(), MissState::Retired);
    assert_eq!(tracker.completed_sweeps(), 3);
    assert_eq!(tracker.last_sequence(), Some(7));
    Ok(())
}

#[test]
fn changed_authority_discards_a_pending_miss_before_counting_again() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let original = authority(scope.clone(), "p", 1)?;
    let changed = authority(scope.clone(), "q", 2)?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope)?;

    assert_eq!(
        tracker.observe(completed(
            "original-miss",
            1,
            &original,
            ResourceObservation::Missing
        ))?,
        MissTransition::FirstMiss
    );
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(
        tracker.observe(completed(
            "changed-authority-miss",
            2,
            &changed,
            ResourceObservation::Missing
        ))?,
        MissTransition::RebasedFirstMiss
    );
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(
        tracker.observe(completed(
            "new-authority-miss-one",
            3,
            &changed,
            ResourceObservation::Missing
        ))?,
        MissTransition::ThresholdReached
    );
    assert_eq!(tracker.state(), MissState::Retired);
    assert_eq!(tracker.completed_sweeps(), 3);
    assert_eq!(tracker.last_sequence(), Some(3));
    Ok(())
}

#[test]
fn sightings_reset_and_changed_authority_requires_two_new_comparable_misses()
-> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let initial = authority(scope.clone(), "p", 1)?;
    let changed = authority(scope.clone(), "q", 2)?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope.clone())?;

    assert_eq!(
        tracker.observe(completed(
            "miss-a",
            1,
            &initial,
            ResourceObservation::Missing
        ))?,
        MissTransition::FirstMiss
    );
    assert_eq!(
        tracker.observe(completed(
            "miss-b",
            2,
            &initial,
            ResourceObservation::Missing
        ))?,
        MissTransition::ThresholdReached
    );
    assert_eq!(tracker.state(), MissState::Retired);
    assert_eq!(
        tracker.observe(completed(
            "present",
            3,
            &initial,
            ResourceObservation::Present
        ))?,
        MissTransition::Recovered
    );
    assert_eq!(tracker.state(), MissState::Clear);
    assert_eq!(
        tracker.observe(completed(
            "miss-c",
            4,
            &initial,
            ResourceObservation::Missing
        ))?,
        MissTransition::FirstMiss
    );
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(
        tracker.observe(completed(
            "miss-d",
            5,
            &initial,
            ResourceObservation::Missing
        ))?,
        MissTransition::ThresholdReached
    );
    assert_eq!(tracker.state(), MissState::Retired);
    assert_eq!(
        tracker.observe(completed(
            "changed-authority",
            6,
            &changed,
            ResourceObservation::Missing
        ))?,
        MissTransition::RebasedFirstMiss
    );
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(
        tracker.observe(completed(
            "changed-second",
            7,
            &changed,
            ResourceObservation::Missing
        ))?,
        MissTransition::ThresholdReached
    );
    let same_prefix_new_generation = authority(scope, "q", 3)?;
    assert_eq!(
        tracker.observe(completed(
            "new-generation",
            8,
            &same_prefix_new_generation,
            ResourceObservation::Missing
        ))?,
        MissTransition::RebasedFirstMiss
    );
    assert_eq!(tracker.state(), MissState::First);
    Ok(())
}

#[test]
fn present_sighting_resets_one_pending_miss_before_two_fresh_misses() -> Result<(), Box<dyn Error>>
{
    let scope = scope()?;
    let authority = authority(scope.clone(), "p", 1)?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope)?;

    assert_eq!(
        tracker.observe(completed(
            "miss-before-sighting",
            1,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::FirstMiss
    );
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(
        tracker.observe(completed(
            "present-reset",
            2,
            &authority,
            ResourceObservation::Present
        ))?,
        MissTransition::Sighted
    );
    assert_eq!(tracker.state(), MissState::Clear);
    assert_eq!(
        tracker.observe(completed(
            "fresh-miss-one",
            3,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::FirstMiss
    );
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(
        tracker.observe(completed(
            "fresh-miss-two",
            4,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::ThresholdReached
    );
    assert_eq!(tracker.state(), MissState::Retired);
    assert_eq!(tracker.completed_sweeps(), 4);
    assert_eq!(tracker.last_sequence(), Some(4));
    Ok(())
}
#[test]
fn repeated_present_sightings_keep_clear_state() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let authority = authority(scope.clone(), "p", 1)?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope)?;

    assert_eq!(
        tracker.observe(completed(
            "present-1",
            1,
            &authority,
            ResourceObservation::Present
        ))?,
        MissTransition::Sighted
    );
    assert_eq!(tracker.state(), MissState::Clear);
    assert_eq!(
        tracker.observe(completed(
            "present-2",
            2,
            &authority,
            ResourceObservation::Present
        ))?,
        MissTransition::Sighted
    );
    assert_eq!(tracker.state(), MissState::Clear);
    assert_eq!(
        tracker.observe(completed(
            "miss-1",
            3,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::FirstMiss
    );
    assert_eq!(tracker.state(), MissState::First);
    Ok(())
}

#[test]
fn invalid_sweep_id_and_sequence_leave_tracker_unchanged() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let authority = authority(scope.clone(), "p", 1)?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope)?;
    assert_eq!(
        tracker.observe(completed(
            "bad\n",
            1,
            &authority,
            ResourceObservation::Missing
        )),
        Err(MissError::SweepIdentity)
    );
    assert_eq!(
        tracker.observe(completed(
            "hidden\u{0085}",
            1,
            &authority,
            ResourceObservation::Missing
        )),
        Err(MissError::SweepIdentity)
    );
    assert_eq!(
        tracker.observe(completed(
            "zero",
            0,
            &authority,
            ResourceObservation::Missing
        )),
        Err(MissError::SweepSequence)
    );
    assert_eq!(tracker.state(), MissState::Clear);
    assert_eq!(tracker.last_sequence(), None);
    assert_eq!(tracker.completed_sweeps(), 0);
    Ok(())
}

#[test]
fn restored_tracker_rejects_replay_then_recovers_and_counts_fresh_misses()
-> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let authority = authority(scope.clone(), "p", 1)?;
    let resource = resource("bucket-a")?;
    let mut tracker = MissTracker::new(resource.clone(), scope.clone())?;
    assert_eq!(
        tracker.observe(completed(
            "sweep-1",
            1,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::FirstMiss
    );

    let mut restored = MissTracker::restore(
        resource.clone(),
        scope.clone(),
        tracker.state(),
        tracker.authority().cloned(),
        tracker.last_sequence(),
        tracker.completed_sweep_ids().iter().cloned().collect(),
    )?;
    assert_eq!(
        restored.observe(completed(
            "sweep-1",
            2,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::Replayed
    );
    assert_eq!(restored.state(), MissState::First);
    assert_eq!(
        restored.observe(completed(
            "sweep-2",
            2,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::ThresholdReached
    );

    let mut recovered = MissTracker::restore(
        resource.clone(),
        scope.clone(),
        restored.state(),
        restored.authority().cloned(),
        restored.last_sequence(),
        restored.completed_sweep_ids().iter().cloned().collect(),
    )?;
    assert_eq!(
        recovered.observe(completed(
            "sweep-3",
            3,
            &authority,
            ResourceObservation::Present
        ))?,
        MissTransition::Recovered
    );
    assert_eq!(
        recovered.observe(completed(
            "sweep-4",
            4,
            &authority,
            ResourceObservation::Missing
        ))?,
        MissTransition::FirstMiss
    );
    assert_eq!(recovered.state(), MissState::First);
    assert_eq!(recovered.completed_sweeps(), 4);
    Ok(())
}

#[test]
fn restore_rejects_duplicate_completed_sweep_ids() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let authority = authority(scope.clone(), "p", 1)?;
    assert!(matches!(
        MissTracker::restore(
            resource("bucket-a")?,
            scope,
            MissState::First,
            Some(authority),
            Some(2),
            vec!["sweep-1".to_owned(), "sweep-1".to_owned()],
        ),
        Err(MissError::SweepIdentity)
    ));
    Ok(())
}

#[test]
fn restored_clear_state_can_have_no_prior_completed_miss_ids() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let tracker = MissTracker::restore(
        resource("bucket-a")?,
        scope,
        MissState::Clear,
        None,
        None,
        Vec::new(),
    )?;
    assert_eq!(tracker.state(), MissState::Clear);
    assert_eq!(tracker.completed_sweeps(), 0);
    Ok(())
}

#[test]
fn restore_rejects_miss_state_without_completed_sweep_provenance() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let authority = authority(scope.clone(), "p", 1)?;
    assert!(matches!(
        MissTracker::restore(
            resource("bucket-a")?,
            scope,
            MissState::First,
            Some(authority),
            Some(2),
            Vec::new(),
        ),
        Err(MissError::AuthorityProvenance)
    ));
    Ok(())
}

#[test]
fn restore_rejects_retired_state_without_two_completed_sweeps() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let authority = authority(scope.clone(), "p", 1)?;
    assert!(matches!(
        MissTracker::restore(
            resource("bucket-a")?,
            scope,
            MissState::Retired,
            Some(authority),
            Some(1),
            vec!["sweep-1".to_owned()],
        ),
        Err(MissError::AuthorityProvenance)
    ));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn failed_scope_does_not_age_a_prior_full_plan_miss() -> Result<(), Box<dyn Error>> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let pool = PgPool::connect(database.url()).await?;
    let (registry, _) = postgres_support::registry(1, None)?;
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    let digest = *store.registry().digest();
    let result = exercise_failed_miss(&store, &pool, digest).await;
    store.close().await;
    pool.close().await;
    database.finish().await?;
    result
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn completed_full_plan_misses_retire_but_selected_plan_cannot_age_them()
-> Result<(), Box<dyn Error>> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let pool = PgPool::connect(database.url()).await?;
    let (registry, _) = postgres_support::registry(1, None)?;
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    let digest = *store.registry().digest();
    let result = exercise_planned_misses(&store, &pool, digest).await;
    store.close().await;
    pool.close().await;
    database.finish().await?;
    result
}

async fn exercise_failed_miss(
    store: &PgStore,
    pool: &PgPool,
    digest: [u8; 32],
) -> Result<(), Box<dyn Error>> {
    let scope = planned_scope()?;
    let resource = planned_resource("bucket-failed")?;
    let account = scope.account().clone();
    commit_planned_sweep(
        store,
        &scope,
        &resource,
        "failed-baseline",
        digest,
        true,
        false,
    )
    .await?;
    commit_planned_sweep(
        store,
        &scope,
        &resource,
        "failed-miss-one",
        digest,
        false,
        false,
    )
    .await?;
    assert_eq!(missing_count(pool, &account, &resource).await?, Some(1));
    commit_failed_planned_sweep(store, &scope, "failed-terminal", digest).await?;
    assert_eq!(missing_count(pool, &account, &resource).await?, Some(1));
    let completed: bool = sqlx::query_scalar(
        "SELECT completed=1 FROM inventory.sweeps WHERE sweep_id='failed-terminal'",
    )
    .fetch_one(pool)
    .await?;
    assert!(!completed);
    Ok(())
}

async fn exercise_planned_misses(
    store: &PgStore,
    pool: &PgPool,
    digest: [u8; 32],
) -> Result<(), Box<dyn Error>> {
    let scope = planned_scope()?;
    let resource = planned_resource("bucket-a")?;
    let account = scope.account().clone();
    commit_planned_sweep(
        store,
        &scope,
        &resource,
        "full-observed",
        digest,
        true,
        false,
    )
    .await?;
    commit_planned_sweep(
        store,
        &scope,
        &resource,
        "full-miss-first-order",
        digest,
        false,
        false,
    )
    .await?;
    assert_eq!(missing_count(pool, &account, &resource).await?, Some(1));
    commit_planned_sweep(
        store,
        &scope,
        &resource,
        "full-observed-reset-order",
        digest,
        true,
        false,
    )
    .await?;
    assert_eq!(missing_count(pool, &account, &resource).await?, Some(0));
    commit_planned_sweep(
        store,
        &scope,
        &resource,
        "full-miss-one",
        digest,
        false,
        false,
    )
    .await?;
    assert_eq!(missing_count(pool, &account, &resource).await?, Some(1));
    commit_planned_sweep(
        store,
        &scope,
        &resource,
        "selected-absent",
        digest,
        false,
        true,
    )
    .await?;
    assert_eq!(missing_count(pool, &account, &resource).await?, Some(1));
    assert_eq!(
        sqlx::query_scalar::<_, String>(
            "SELECT status FROM inventory.retained_sweeps WHERE sweep_id='selected-absent'"
        )
        .fetch_one(pool)
        .await?,
        "selected"
    );
    commit_planned_sweep(
        store,
        &scope,
        &resource,
        "full-miss-two",
        digest,
        false,
        false,
    )
    .await?;
    assert_eq!(missing_count(pool, &account, &resource).await?, None);
    commit_planned_sweep(
        store,
        &scope,
        &resource,
        "full-recovered",
        digest,
        true,
        false,
    )
    .await?;
    assert_eq!(missing_count(pool, &account, &resource).await?, Some(0));
    commit_planned_sweep(
        store,
        &scope,
        &resource,
        "full-miss-again",
        digest,
        false,
        false,
    )
    .await?;
    assert_eq!(missing_count(pool, &account, &resource).await?, Some(1));
    commit_failed_planned_sweep(store, &scope, "failed-full", digest).await?;
    assert_eq!(missing_count(pool, &account, &resource).await?, Some(1));
    commit_planned_sweep(
        store,
        &scope,
        &resource,
        "full-miss-after-failure",
        digest,
        false,
        false,
    )
    .await?;
    assert_eq!(missing_count(pool, &account, &resource).await?, None);
    let remains: Option<String> =
        sqlx::query_scalar("SELECT id FROM inventory.resources WHERE account=$1 AND id=$2")
            .bind(account.as_str())
            .bind(resource.id.as_str())
            .fetch_optional(pool)
            .await?;
    assert_eq!(remains, None);
    Ok(())
}

async fn commit_failed_planned_sweep(
    store: &PgStore,
    scope: &ScopeKey,
    sweep_name: &str,
    catalog_digest: [u8; 32],
) -> Result<(), Box<dyn Error>> {
    let account = scope.account().clone();
    let sweep = SweepId::new(sweep_name.to_owned())?;
    let selection = planned_selection(account.clone(), false)?;
    let plan = SweepPlan::new(selection, catalog_digest, [scope])?;
    store
        .create_sweep_manifest_with_plan(&sweep, &account, &plan)
        .await?;
    let work = WorkSpec::new(sweep.clone(), scope.clone(), None, Vec::new())?;
    store.seed_works(&[work]).await?;
    let lease = store
        .claim(&sweep, 1, 10_000)
        .await?
        .ok_or("missing planned failure lease")?;
    store
        .finish_scope(lease, ScopeOutcome::Failed, 3, Some("scope failed"))
        .await?;
    Ok(())
}

fn planned_resource(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Example::Kind0")?,
        id: ResourceId::parse(id)?,
    })
}

fn planned_scope() -> Result<ScopeKey, Box<dyn Error>> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?)
}

async fn commit_planned_sweep(
    store: &PgStore,
    scope: &ScopeKey,
    resource: &ResourceKey,
    sweep_name: &str,
    catalog_digest: [u8; 32],
    observe_resource: bool,
    selected: bool,
) -> Result<(), Box<dyn Error>> {
    let account = scope.account().clone();
    let sweep = SweepId::new(sweep_name.to_owned())?;
    let selection = planned_selection(account.clone(), selected)?;
    let plan = SweepPlan::new(selection, catalog_digest, [scope])?;
    store
        .create_sweep_manifest_with_plan(&sweep, &account, &plan)
        .await?;
    let work = WorkSpec::new(sweep.clone(), scope.clone(), None, Vec::new())?;
    store.seed_works(&[work]).await?;
    let lease = store
        .claim(&sweep, 1, 10_000)
        .await?
        .ok_or("missing planned lease")?;
    let observations = planned_observations(resource, observe_resource)?;
    store
        .commit_page(PageCommit {
            lease,
            observations,
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: None,
            continuation_digest: None,
            children: Vec::new(),
            done: true,
            observed_at_ms: 2,
        })
        .await?;
    Ok(())
}

fn planned_selection(account: AccountId, selected: bool) -> Result<SweepSelection, Box<dyn Error>> {
    Ok(SweepSelection::from_dimensions(
        if selected {
            SweepSelectionMode::Selected
        } else {
            SweepSelectionMode::Full
        },
        account,
        SweepPartition::Aws,
        if selected {
            vec![Region::parse("us-east-1")?]
        } else {
            Vec::new()
        },
        &[],
    )?)
}

fn planned_observations(
    resource: &ResourceKey,
    observed: bool,
) -> Result<Vec<Observation>, Box<dyn Error>> {
    if !observed {
        return Ok(Vec::new());
    }
    let empty = Record::encode(&Value::Map(BTreeMap::new()))?;
    Ok(vec![Observation::new(
        resource.clone(),
        empty,
        &Exclusions::none(),
        None,
    )?])
}

async fn missing_count(
    pool: &PgPool,
    account: &AccountId,
    resource: &ResourceKey,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT missing_complete FROM inventory.resource_scopes WHERE account=$1 AND id=$2",
    )
    .bind(account.as_str())
    .bind(resource.id.as_str())
    .fetch_optional(pool)
    .await
}
