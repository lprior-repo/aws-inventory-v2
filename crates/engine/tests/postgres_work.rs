#[path = "postgres_support/catalog_store.rs"]
mod catalog_store;
mod postgres_support;
#[path = "postgres_work/success.rs"]
mod success;

use inventory_core::inventory::{
    AccountId, OperationId, Region, ScopeKey, ScopeOutcome, ServiceId,
};
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, StoreError, SweepId, WorkLease, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use postgres_support::{TestResult, registry};
use sqlx::PgPool;

async fn run(check: impl AsyncFn(&PgStore, &PgPool, &str) -> TestResult) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let pool = PgPool::connect(database.url()).await?;
    let (registry, _) = registry(1, None)?;
    let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
    let result = check(&store, &pool, database.url()).await;
    store.close().await;
    pool.close().await;
    database.finish().await?;
    result
}

fn work(sweep: &str, region: &str) -> TestResult<WorkSpec> {
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse(region)?,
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

async fn claim(store: &PgStore, sweep: &str, at: i64) -> TestResult<WorkLease> {
    Ok(store
        .claim(&SweepId::new(sweep.to_owned())?, at, 60_000)
        .await?
        .ok_or("missing lease")?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_two_regions_when_claimed_then_fenced() -> TestResult {
    run(identity).await
}

async fn identity(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    store
        .seed_works(&[work("s", "us-east-1")?, work("s", "us-west-2")?])
        .await?;
    let first = claim(store, "s", 100).await?;
    let second = claim(store, "s", 100).await?;
    let mut regions = [
        first.scope().region().as_str(),
        second.scope().region().as_str(),
    ];
    regions.sort_unstable();
    assert_eq!(regions, ["us-east-1", "us-west-2"]);
    assert!(store.claim(first.sweep(), 119, 20).await?.is_none());
    expire_leases(pool, first.sweep()).await?;
    let reclaimed = claim(store, "s", 120).await?;
    assert_eq!(reclaimed.scope(), first.scope());
    assert!(matches!(
        store
            .finish_scope(first, ScopeOutcome::Partial, 121, None)
            .await,
        Err(StoreError::StaleLease)
    ));
    store
        .finish_scope(reclaimed, ScopeOutcome::Partial, 121, None)
        .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_two_connections_when_claimed_then_scopes_are_distinct() -> TestResult {
    run(concurrent_claim).await
}

async fn concurrent_claim(store: &PgStore, _: &PgPool, url: &str) -> TestResult {
    store
        .seed_works(&[work("s", "us-east-1")?, work("s", "us-west-2")?])
        .await?;
    let other =
        crate::postgres_work::catalog_store::open_store(url, PgWriteConfig::default()).await?;
    let (left, right) = tokio::join!(claim(store, "s", 100), claim(&other, "s", 100));
    assert_ne!(left?.scope(), right?.scope());
    other.close().await;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_two_sweeps_when_seeded_then_one_identity_wins() -> TestResult {
    run(concurrent_seed).await
}

async fn concurrent_seed(store: &PgStore, _: &PgPool, url: &str) -> TestResult {
    let other =
        crate::postgres_work::catalog_store::open_store(url, PgWriteConfig::default()).await?;
    let a = [work("a", "us-east-1")?];
    let b = [work("b", "us-east-1")?];
    let (a, b) = tokio::join!(store.seed_works(&a), other.seed_works(&b));
    assert!(matches!(
        (a, b),
        (Ok(()), Err(StoreError::ActiveSweepConflict))
            | (Err(StoreError::ActiveSweepConflict), Ok(()))
    ));
    other.close().await;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_fresh_seed_when_inserted_then_last_complete_uses_sentinel()
-> TestResult {
    run(fresh_seed_sentinel).await
}

async fn fresh_seed_sentinel(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let item = work("fresh", "us-east-1")?;
    store.seed_works(std::slice::from_ref(&item)).await?;
    let last_complete: i64 =
        sqlx::query_scalar("SELECT last_complete FROM inventory.work_queue WHERE sweep_id=$1")
            .bind(item.sweep().as_str())
            .fetch_one(pool)
            .await?;
    assert_eq!(last_complete, -1);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_manifests_when_resumed_then_checked() -> TestResult {
    run(resume).await
}

async fn resume(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s".to_owned())?;
    store.seed_works(&[work("s", "us-east-1")?]).await?;
    check_manifest(store, &sweep, &account).await?;
    check_expired(store, pool, &sweep, &account).await?;
    let now = i64::try_from(std::time::UNIX_EPOCH.elapsed()?.as_millis())?;
    // This case needs a live owner throughout several database round trips.
    // The expiry fixture is separately and explicitly dated in PostgreSQL.
    let lease = store
        .claim(&sweep, now, 60_000)
        .await?
        .ok_or("missing live lease")?;
    let resumed = store.resume_sweep(&sweep, &account).await;
    assert!(
        matches!(&resumed, Err(StoreError::LiveLease)),
        "{resumed:?}"
    );
    let at = now.checked_add(1).ok_or("overflow")?;
    store
        .finish_scope(lease, ScopeOutcome::Complete, at, None)
        .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_resume_then_pending_claim_is_fenced() -> TestResult {
    run(resume_pending_claim).await
}

async fn resume_pending_claim(store: &PgStore, pool: &PgPool, url: &str) -> TestResult {
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("resume-race".to_owned())?;
    store
        .create_sweep_manifest(&sweep, account.as_str())
        .await?;
    store
        .seed_works(&[
            work("resume-race", "us-east-1")?,
            work("resume-race", "us-west-2")?,
        ])
        .await?;
    let first = claim(store, "resume-race", 100).await?;
    let second = claim(store, "resume-race", 100).await?;
    let (pending, _expiring) = if first.scope() < second.scope() {
        (first, second)
    } else {
        (second, first)
    };
    store.release_lease(pending).await?;
    expire_leases(pool, &sweep).await?;

    // Keep the later leased row locked so the public resume operation pauses
    // after it has acquired earlier rows in scope-key order. A concurrent
    // unguarded claim must skip the earlier pending row locked by resume.
    let mut blocker = pool.begin().await?;
    let locked: (i64, i64) = sqlx::query_as(
        "SELECT state,lease_until FROM inventory.work_queue WHERE sweep_id=$1 ORDER BY scope_key DESC LIMIT 1 FOR UPDATE",
    )
    .bind(sweep.as_str())
    .fetch_one(&mut *blocker)
    .await?;
    assert_eq!(locked, (1, 0));
    let resumer =
        crate::postgres_work::catalog_store::open_store(url, PgWriteConfig::default()).await?;
    let resume_account = account.clone();
    let resume_sweep = sweep.clone();
    let resume = tokio::spawn(async move {
        let result = resumer.resume_sweep(&resume_sweep, &resume_account).await;
        resumer.close().await;
        result
    });
    let during_resume: TestResult<Option<WorkLease>> = async {
        if !wait_for_lock_wait(
            pool,
            &resume,
            "SELECT %generation,lease_until>% AS live FROM work_queue%",
        )
        .await?
        {
            return Err("resume did not block on the deliberately locked expired lease".into());
        }
        let now = i64::try_from(std::time::UNIX_EPOCH.elapsed()?.as_millis())?;
        Ok(store.claim(&sweep, now, 60_000).await?)
    }
    .await;

    let unlocked = blocker.rollback().await;
    let resumed = resume.await;
    unlocked?;
    if during_resume?.is_some() {
        return Err("pending claim acquired a row while resume held its all-row lock".into());
    }
    resumed??;
    let now = i64::try_from(std::time::UNIX_EPOCH.elapsed()?.as_millis())?;
    let current = store
        .claim(&sweep, now, 60_000)
        .await?
        .ok_or("pending claim returned no lease after resume")?;
    store
        .finish_scope(
            current,
            ScopeOutcome::Partial,
            now.checked_add(1).ok_or("time overflow")?,
            None,
        )
        .await?;
    Ok(())
}

async fn wait_for_lock_wait<T>(
    pool: &PgPool,
    task: &tokio::task::JoinHandle<T>,
    query_pattern: &str,
) -> Result<bool, Box<dyn std::error::Error>> {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        if task.is_finished() {
            return Ok(false);
        }
        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid() AND state='active' AND wait_event_type='Lock' AND query LIKE $1)",
        )
        .bind(query_pattern)
        .fetch_one(pool)
        .await?;
        if waiting {
            return Ok(true);
        }
        if tokio::time::Instant::now() >= deadline {
            return Ok(false);
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

async fn check_manifest(store: &PgStore, sweep: &SweepId, account: &AccountId) -> TestResult {
    assert!(matches!(
        store.resume_sweep(sweep, account).await,
        Err(StoreError::AccountMismatch(_, None))
    ));
    store.create_sweep_manifest(sweep, account.as_str()).await?;
    let wrong = AccountId::parse("222222222222")?;
    assert!(matches!(
        store.resume_sweep(sweep, &wrong).await,
        Err(StoreError::AccountMismatch(_, Some(_)))
    ));
    Ok(())
}

async fn expire_leases(pool: &PgPool, sweep: &SweepId) -> TestResult {
    sqlx::query("UPDATE inventory.work_queue SET lease_until=0 WHERE sweep_id=$1 AND state=1")
        .bind(sweep.as_str())
        .execute(pool)
        .await?;
    Ok(())
}

async fn check_expired(
    store: &PgStore,
    pool: &PgPool,
    sweep: &SweepId,
    account: &AccountId,
) -> TestResult {
    let old = claim(store, "s", 100).await?;
    expire_leases(pool, sweep).await?;
    store.resume_sweep(sweep, account).await?;
    assert!(matches!(
        store
            .finish_scope(old, ScopeOutcome::Partial, 101, None)
            .await,
        Err(StoreError::StaleLease)
    ));
    // The failed finish drops its SQLx transaction. Wait for its asynchronous
    // rollback to release the row before the next SKIP LOCKED claim.
    let state: i64 =
        sqlx::query_scalar("SELECT state FROM inventory.work_queue WHERE sweep_id=$1 FOR UPDATE")
            .bind(sweep.as_str())
            .fetch_one(pool)
            .await?;
    assert_eq!(state, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_max_generation_when_claimed_then_overflow_is_atomic() -> TestResult {
    run(overflow).await
}

async fn overflow(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    store.seed_works(&[work("s", "us-east-1")?]).await?;
    sqlx::query("UPDATE inventory.work_queue SET generation=9223372036854775807")
        .execute(pool)
        .await?;
    let sweep = SweepId::new("s".to_owned())?;
    assert!(matches!(
        store.claim(&sweep, 100, 20).await,
        Err(StoreError::LeaseGenerationOverflow)
    ));
    let state: i64 = sqlx::query_scalar("SELECT state FROM inventory.work_queue")
        .fetch_one(pool)
        .await?;
    assert_eq!(state, 0);
    assert!(store.claim(&sweep, i64::MAX, 1).await.is_err());
    assert!(store.claim(&sweep, -1, 1).await.is_err());
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_5001_scopes_when_seeded_then_all_batches_persist() -> TestResult {
    run(batches).await
}

async fn batches(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let works = (0..5_001)
        .map(|n| work("s", &format!("us-east-{n}")))
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    store.seed_works(&works).await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue")
        .fetch_one(pool)
        .await?;
    assert_eq!(count, 5_001);
    let start = std::time::Instant::now();
    for _ in 0..100 {
        let lease = claim(store, "s", 100).await?;
        store
            .finish_scope(lease, ScopeOutcome::Complete, 101, None)
            .await?;
    }
    eprintln!(
        "P9 claims=100 elapsed_us={} workload=empty_scopes",
        start.elapsed().as_micros()
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_invalid_context_when_seeded_then_batch_is_atomic() -> TestResult {
    run(invalid_batch).await
}

async fn invalid_batch(store: &PgStore, _: &PgPool, _: &str) -> TestResult {
    let good = work("s", "us-east-1")?;
    let bad = good.clone().with_context(vec![0])?;
    assert!(store.seed_works(&[good, bad]).await.is_err());
    assert!(store.discover_active_sweep().await?.is_none());
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_unavailable_regions_when_seeded_then_only_supported_scopes_run()
-> TestResult {
    run(unavailable_regions).await
}

async fn unavailable_regions(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let sweep = SweepId::new("regions".to_owned())?;
    let mut unavailable = work("regions", "ap-northeast-3")?;
    unavailable.mark_region_unavailable();
    let supported = work("regions", "us-west-2")?;
    let mut child = work("regions", "us-west-1")?;
    child.mark_region_unavailable();

    store.seed_works(&[unavailable, supported.clone()]).await?;
    let lease = claim(store, "regions", 100).await?;
    assert_eq!(lease.scope(), supported.scope());
    store
        .commit_page(inventory_engine::inventory::PageCommit {
            lease,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: None,
            continuation_digest: None,
            children: vec![child],
            done: true,
            observed_at_ms: 101,
        })
        .await?;
    assert!(store.claim(&sweep, 102, 20).await?.is_none());
    let summary = store.sweep_summary(&sweep).await?;
    assert_eq!(
        (
            summary.complete_scopes,
            summary.unobserved_scopes,
            summary.work_pending
        ),
        (1, 0, 0)
    );

    let grouped: Vec<(String, Option<String>, i64)> = sqlx::query_as(
        "SELECT outcome,detail,count(*) FROM inventory.scope_outcomes WHERE sweep_id=$1 GROUP BY outcome,detail ORDER BY outcome",
    ).bind(sweep.as_str()).fetch_all(pool).await?;
    assert_eq!(
        grouped,
        [
            ("complete".to_owned(), None, 1),
            (
                "unobserved".to_owned(),
                Some(WorkSpec::REGION_UNAVAILABLE_DETAIL.to_owned()),
                2
            ),
        ]
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn authority_upgrade_keeps_legacy_rows_and_accepts_new_writes() -> TestResult {
    run(upgrade_authority).await
}

async fn upgrade_authority(store: &PgStore, pool: &PgPool, url: &str) -> TestResult {
    store.seed_works(&[work("upgrade", "us-east-1")?]).await?;
    sqlx::query("ALTER TABLE inventory.work_queue DROP COLUMN authority_key")
        .execute(pool)
        .await?;
    let reopened = catalog_store::open_store(url, PgWriteConfig::default()).await?;
    reopened
        .seed_works(&[work("upgrade", "us-east-2")?])
        .await?;
    let counts: (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE authority_key IS NULL),
                count(*) FILTER (WHERE authority_key=''::bytea)
         FROM inventory.work_queue WHERE sweep_id='upgrade'",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(counts, (1, 1));
    for _ in 0..2 {
        let lease = claim(&reopened, "upgrade", 100).await?;
        reopened
            .finish_scope(lease, ScopeOutcome::Complete, 101, None)
            .await?;
    }
    let summary = reopened
        .sweep_summary(&SweepId::new("upgrade".to_owned())?)
        .await?;
    assert_eq!(summary.complete_scopes, 2);
    reopened.close().await;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn seed_priority_and_first_spec_survive_history_and_chunk_boundaries() -> TestResult {
    run(async |store, pool, _| {
        let previous = work("earlier", "us-east-1")?;
        store.seed_works(&[previous]).await?;
        let lease = claim(store, "earlier", 50).await?;
        store.finish_scope(lease, ScopeOutcome::Complete, 77, None).await?;
        let repeated = work("later","us-east-1")?;
        let mut batch = vec![repeated.clone(); 5_000];
        let mut excluded = repeated;
        excluded.mark_region_unavailable();
        batch.push(excluded);
        batch.push(work("later","us-west-1")?);
        store.seed_works(&batch).await?;
        let priority: Vec<(i64,i64)> = sqlx::query_as(
            "SELECT last_complete,state FROM inventory.work_queue WHERE sweep_id='later' ORDER BY last_complete",
        ).fetch_all(pool).await?;
        assert_eq!(priority, [(-1,0),(77,0)]);
        let lease = claim(store, "later", 99).await?;
        assert_eq!(lease.scope().region().as_str(),"us-west-1");
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn mixed_sweeps_cannot_seed_each_others_work() -> TestResult {
    run(async |store, pool, _| {
        let mixed = [work("one", "us-east-1")?, work("two", "us-west-1")?];
        assert!(matches!(
            store.seed_works(&mixed).await,
            Err(StoreError::Invalid(
                "batch work items must share one sweep and account"
            ))
        ));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue")
            .fetch_one(pool)
            .await?;
        assert_eq!(count, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and preloaded pg_stat_statements"]
async fn standalone_claim_only_counts_depth_when_requested_and_work_is_returned() -> TestResult {
    run(async |store, pool, _| {
        sqlx::query("CREATE EXTENSION pg_stat_statements")
            .execute(pool)
            .await?;
        let sweep = SweepId::new("count-claims".to_owned())?;
        store
            .seed_works(&[
                work("count-claims", "us-east-1")?,
                work("count-claims", "us-west-2")?,
            ])
            .await?;
        let mut before = statement_count(pool).await?;
        for (depth, expected_rows, expected_depth) in
            [(false, 1, None), (true, 1, Some(2)), (true, 0, None)]
        {
            let claimed = if depth {
                store.claim_batch_with_depth(&sweep, 100, 60_000, 1).await?
            } else {
                store.claim_batch(&sweep, 100, 60_000, 1).await?
            };
            let after = statement_count(pool).await?;
            if claimed.len() != expected_rows
                || claimed.first().and_then(|lease| lease.pending_work()) != expected_depth
            {
                return Err("claim row count or pending depth mismatch".into());
            }
            if after.checked_sub(before) != Some(1) {
                return Err("standalone claim must issue exactly one statement".into());
            }
            before = after;
        }
        Ok(())
    })
    .await
}

async fn statement_count(pool: &PgPool) -> TestResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(sum(calls),0)::bigint FROM pg_stat_statements
         WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database())
           AND query NOT IN ('BEGIN','BEGIN ISOLATION LEVEL READ COMMITTED','COMMIT','ROLLBACK')
           AND query NOT LIKE '%pg_stat_statements%'",
    )
    .fetch_one(pool)
    .await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cold_chain_priority_preserves_completion_history_and_scope_identity() -> TestResult {
    run(cold_chain_order).await
}

async fn cold_chain_order(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let mut previous = work("previous", "us-east-1")?;
    previous.prioritize_cold_start();
    store
        .create_sweep_manifest(previous.sweep(), "123456789012")
        .await?;
    store.seed_works(&[previous]).await?;
    store
        .finish_scope(
            claim(store, "previous", 1).await?,
            ScopeOutcome::Complete,
            42,
            None,
        )
        .await?;

    let mut prior = work("next", "us-east-1")?;
    prior.prioritize_cold_start();
    let ordinary = work("next", "us-west-1")?;
    let mut chain = work("next", "us-west-2")?;
    chain.prioritize_cold_start();
    let roots = [prior.clone(), ordinary.clone(), chain.clone()];
    store.seed_works(&roots).await?;
    store.seed_works(&roots).await?;
    let ages: Vec<(i64, bool)> = sqlx::query_as(
        "SELECT last_complete,early_start FROM inventory.work_queue WHERE sweep_id='next' ORDER BY last_complete,early_start DESC",
    )
    .fetch_all(pool)
    .await?;
    assert_eq!(ages, [(-1, true), (-1, false), (42, false)]);
    for expected in [chain, ordinary, prior] {
        assert_eq!(claim(store, "next", 100).await?.scope(), expected.scope());
    }
    Ok(())
}
