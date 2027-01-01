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

mod postgres_support;

use std::time::Duration;

use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{
    AccountId, OperationId, Region, ScopeKey, ScopeOutcome, ServiceId,
};
use inventory_engine::cadence::{Action, Millis, RunOutcome, Scheduler};
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, RunStart, SweepId, WorkSpec, last_completed_sweep,
    plan_run,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use postgres_support::{TestResult, registry};

const OWNER: &str = "111111111111";
const OTHER: &str = "222222222222";
const THIRD: &str = "333333333333";

async fn run(check: impl AsyncFn(&PgStore, &DatabaseUrl) -> TestResult) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let (registry, _) = registry(1, None)?;
    let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
    let result = check(&store, &url).await;
    store.close().await;
    database.finish().await?;
    result
}

async fn restart<T>(
    seed: impl AsyncFn(&PgStore) -> TestResult<T>,
    check: impl AsyncFn(&PgStore) -> TestResult,
) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = restart_in(&database, seed, check).await;
    database.finish().await?;
    result
}

async fn restart_in<T>(
    database: &TestDatabase,
    seed: impl AsyncFn(&PgStore) -> TestResult<T>,
    check: impl AsyncFn(&PgStore) -> TestResult,
) -> TestResult {
    let url = DatabaseUrl::parse(database.url())?;
    let (registry, catalog) = registry(1, None)?;
    let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
    let seeded = seed(&store).await;
    store.close().await;
    seeded?;
    let runtime = RuntimeCatalog::from_bytes(&catalog)?;
    let reopened = PgStore::open(&url, PgWriteConfig::default(), &runtime).await?;
    let result = check(&reopened).await;
    reopened.close().await;
    result
}

fn account(id: &str) -> TestResult<AccountId> {
    Ok(AccountId::parse(id)?)
}

fn work(sweep: &str, owner: &str) -> TestResult<WorkSpec> {
    let scope = ScopeKey::new(
        AccountId::parse(owner)?,
        Region::parse("us-east-1")?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?;
    Ok(WorkSpec::new(
        SweepId::new(sweep.to_owned())?,
        scope,
        None,
        Vec::new(),
    )?)
}

async fn seed_pending(store: &PgStore, sweep: &str, owner: &str) -> TestResult<SweepId> {
    let id = SweepId::new(sweep.to_owned())?;
    store.create_sweep_manifest(&id, owner).await?;
    store.seed_works(&[work(sweep, owner)?]).await?;
    Ok(id)
}

async fn finish(store: &PgStore, sweep: &SweepId, outcome: ScopeOutcome, at: i64) -> TestResult {
    let lease = store
        .claim(sweep, at, 60_000)
        .await?
        .ok_or("expected claimable work")?;
    store.finish_scope(lease, outcome, at, None).await?;
    Ok(())
}

async fn complete(store: &PgStore, sweep: &SweepId, at: i64) -> TestResult {
    finish(store, sweep, ScopeOutcome::Complete, at).await
}

fn stalest_seed(last: Vec<Option<inventory_engine::inventory::LastSweep>>) -> Vec<Option<Millis>> {
    last.into_iter()
        .map(|sweep| {
            sweep.map(|item_sweep| Millis::new(u64::try_from(item_sweep.ended_at_ms).unwrap_or(0)))
        })
        .collect()
}

async fn seed_for(store: &PgStore, owners: [&str; 3]) -> TestResult<Vec<Option<Millis>>> {
    let mut last = Vec::new();
    for owner in owners {
        last.push(last_completed_sweep(store, owner).await?);
    }
    Ok(stalest_seed(last))
}

#[tokio::test]
async fn postgres_serve_given_a_fresh_database_when_planning_then_a_new_sweep_starts() -> TestResult
{
    run(fresh).await
}

async fn fresh(store: &PgStore, _: &DatabaseUrl) -> TestResult {
    assert_eq!(plan_run(store, &account(OWNER)?).await?, RunStart::Fresh);
    Ok(())
}

#[tokio::test]
async fn postgres_serve_given_pending_work_when_planning_then_the_owner_resumes_and_other_accounts_start_fresh()
-> TestResult {
    run(pending_ownership).await
}

async fn pending_ownership(store: &PgStore, _: &DatabaseUrl) -> TestResult {
    let sweep = seed_pending(store, "pending", OWNER).await?;
    assert_eq!(
        plan_run(store, &account(OWNER)?).await?,
        RunStart::Resume(sweep.clone())
    );
    assert_eq!(plan_run(store, &account(OTHER)?).await?, RunStart::Fresh);
    Ok(())
}

#[tokio::test]
async fn postgres_serve_given_a_completed_sweep_when_planning_then_the_next_cycle_starts_fresh()
-> TestResult {
    run(completed_cycle).await
}

async fn completed_cycle(store: &PgStore, _: &DatabaseUrl) -> TestResult {
    let sweep = seed_pending(store, "done", OWNER).await?;
    complete(store, &sweep, 5_000).await?;
    assert_eq!(plan_run(store, &account(OWNER)?).await?, RunStart::Fresh);
    let last = last_completed_sweep(store, OWNER)
        .await?
        .ok_or("completed sweep not recorded")?;
    assert_eq!((last.sweep_id.as_str(), last.ended_at_ms), ("done", 5_000));
    assert!(last_completed_sweep(store, OTHER).await?.is_none());
    Ok(())
}

#[tokio::test]
async fn postgres_serve_given_a_failed_sweep_when_querying_history_then_only_the_successful_one_counts()
-> TestResult {
    run(failed_after_success).await
}

async fn failed_after_success(store: &PgStore, _: &DatabaseUrl) -> TestResult {
    let good = seed_pending(store, "good", OWNER).await?;
    complete(store, &good, 1_000).await?;
    let bad = seed_pending(store, "bad", OWNER).await?;
    finish(store, &bad, ScopeOutcome::Failed, 2_000).await?;
    assert_eq!(plan_run(store, &account(OWNER)?).await?, RunStart::Fresh);
    let last = last_completed_sweep(store, OWNER)
        .await?
        .ok_or("successful sweep not recorded")?;
    assert_eq!((last.sweep_id.as_str(), last.ended_at_ms), ("good", 1_000));
    Ok(())
}

#[tokio::test]
async fn postgres_serve_given_unfinished_work_when_querying_history_then_it_is_not_reported_completed()
-> TestResult {
    run(unfinished).await
}

async fn unfinished(store: &PgStore, _: &DatabaseUrl) -> TestResult {
    seed_pending(store, "pending", OWNER).await?;
    assert!(last_completed_sweep(store, OWNER).await?.is_none());
    Ok(())
}

#[tokio::test]
async fn postgres_serve_given_ties_when_querying_history_then_the_latest_end_and_greatest_id_win()
-> TestResult {
    run(ties).await
}

async fn ties(store: &PgStore, _: &DatabaseUrl) -> TestResult {
    for (sweep, at) in [("z", 1_000), ("b", 2_000)] {
        let id = seed_pending(store, sweep, OWNER).await?;
        complete(store, &id, at).await?;
    }
    let id = seed_pending(store, "a", OWNER).await?;
    complete(store, &id, 2_000).await?;
    let last = last_completed_sweep(store, OWNER)
        .await?
        .ok_or("completed sweep not recorded")?;
    assert_eq!((last.sweep_id.as_str(), last.ended_at_ms), ("b", 2_000));
    Ok(())
}

#[tokio::test]
async fn postgres_serve_given_a_restart_with_pending_work_when_planning_then_ownership_persists()
-> TestResult {
    restart(seed_pending_owner, pending_survives_restart).await
}

async fn seed_pending_owner(store: &PgStore) -> TestResult<SweepId> {
    seed_pending(store, "pending", OWNER).await
}

async fn pending_survives_restart(store: &PgStore) -> TestResult {
    let sweep = SweepId::new("pending".to_owned())?;
    assert_eq!(
        plan_run(store, &account(OWNER)?).await?,
        RunStart::Resume(sweep.clone())
    );
    assert_eq!(plan_run(store, &account(OTHER)?).await?, RunStart::Fresh);
    Ok(())
}

#[tokio::test]
async fn postgres_serve_given_a_restart_with_history_when_scheduling_then_staleness_is_followed()
-> TestResult {
    restart(seed_history, schedule_after_restart).await
}

async fn seed_history(store: &PgStore) -> TestResult {
    let newer = seed_pending(store, "newer", OWNER).await?;
    complete(store, &newer, 2_000).await?;
    let older = seed_pending(store, "older", OTHER).await?;
    complete(store, &older, 1_000).await?;
    Ok(())
}

async fn schedule_after_restart(store: &PgStore) -> TestResult {
    let seed = seed_for(store, [OWNER, OTHER, THIRD]).await?;
    let mut scheduler = Scheduler::seeded(Duration::from_secs(60), seed, Millis::new(3_000))?;
    let mut order = Vec::new();
    while let Action::Run { profile } = scheduler.next_action(Millis::new(3_000)) {
        order.push(profile);
        scheduler.record(profile, RunOutcome::Completed, Millis::new(3_000))?;
    }
    assert_eq!(order, vec![2, 1, 0]);
    Ok(())
}

#[tokio::test]
async fn postgres_serve_given_unidentified_work_when_scheduling_then_only_its_account_is_deferred()
-> TestResult {
    run(deferred_profile).await
}

async fn deferred_profile(store: &PgStore, _: &DatabaseUrl) -> TestResult {
    let sweep = SweepId::new("pending".to_owned())?;
    store.seed_works(&[work(sweep.as_str(), OWNER)?]).await?;
    let accounts = [account(OWNER)?, account(OTHER)?];
    let mut scheduler = Scheduler::seeded(
        Duration::from_secs(60),
        vec![None, None],
        Millis::new(3_000),
    )?;
    while let Action::Run { profile } = scheduler.next_action(Millis::new(3_000)) {
        let account = accounts
            .get(profile)
            .ok_or("scheduler returned an invalid account profile")?;
        let outcome = match plan_run(store, account).await? {
            RunStart::Blocked(blocked) => {
                assert_eq!(blocked, sweep);
                RunOutcome::NotOwner
            }
            RunStart::Resume(_) | RunStart::Fresh => RunOutcome::Completed,
        };
        scheduler.record(profile, outcome, Millis::new(3_000))?;
    }
    assert_eq!(
        scheduler.last_completed(),
        &[None, Some(Millis::new(3_000))]
    );
    Ok(())
}

#[tokio::test]
async fn postgres_serve_manifest_wakes_only_the_deferred_owner_and_closes_registration_race()
-> TestResult {
    run(manifest_wake).await
}

async fn manifest_wake(store: &PgStore, url: &DatabaseUrl) -> TestResult {
    let queued = work("legacy-without-manifest", OWNER)?;
    store.seed_works(std::slice::from_ref(&queued)).await?;
    let id = queued.sweep().clone();
    let owner = account(OWNER)?;
    assert_eq!(
        plan_run(store, &owner).await?,
        RunStart::Blocked(id.clone())
    );
    let deferred = [(id.clone(), account(OTHER)?), (id.clone(), owner.clone())];
    let (_, catalog) = registry(1, None)?;
    let runtime = RuntimeCatalog::from_bytes(&catalog)?;
    let single = PgStore::open(url, PgWriteConfig::new(1)?, &runtime).await?;
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(5), single.wait_for_manifest(&deferred)).await??,
        None
    );
    single.close().await;
    let waiting = store.wait_for_manifest(&deferred);
    tokio::pin!(waiting);
    assert!(
        tokio::time::timeout(Duration::from_millis(100), &mut waiting)
            .await
            .is_err()
    );
    let unrelated = SweepId::new("unrelated-queued-sweep".to_owned())?;
    store
        .seed_works(&[work(unrelated.as_str(), OTHER)?])
        .await?;
    store.create_sweep_manifest(&unrelated, OTHER).await?;
    assert!(
        tokio::time::timeout(Duration::from_millis(50), &mut waiting)
            .await
            .is_err()
    );
    store.create_sweep_manifest(&id, OWNER).await?;
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(5), waiting).await??,
        Some(1)
    );
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(5), store.wait_for_manifest(&deferred)).await??,
        Some(1)
    );
    assert_eq!(plan_run(store, &owner).await?, RunStart::Resume(id));
    Ok(())
}
