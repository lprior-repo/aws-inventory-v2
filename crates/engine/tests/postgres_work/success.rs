use super::postgres_support::TestResult;
use super::{claim, run, work};
use inventory_core::inventory::ScopeOutcome;
use inventory_engine::inventory::{PageCommit, PgStore, StoreError, SweepId};
use sqlx::PgPool;

const ACCOUNT: &str = "123456789012";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_all_scopes_complete_when_drained_then_freshness_is_recorded()
-> TestResult {
    run(complete_sweep).await
}

async fn complete_sweep(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    manifest(store, "s", &["us-east-1"]).await?;
    let lease = claim(store, "s", 100).await?;
    store
        .finish_scope(lease, ScopeOutcome::Complete, 101, None)
        .await?;
    assert_eq!(freshness(pool, "s").await?, (1, 101));
    // The completion fence admits idempotent retries only. Neither replay
    // nor a rejected new scope may move the published freshness timestamp.
    store.seed_works(&[work("s", "us-east-1")?]).await?;
    assert!(matches!(
        store.seed_works(&[work("s", "us-west-2")?]).await,
        Err(StoreError::Invalid("completed sweep cannot admit new work"))
    ));
    assert!(
        store
            .claim(&SweepId::new("s".to_owned())?, 500, 10_000)
            .await?
            .is_none()
    );
    assert_eq!(freshness(pool, "s").await?, (1, 101));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_reverse_commit_order_when_drained_then_latest_observation_wins()
-> TestResult {
    run(reverse_order).await
}

async fn reverse_order(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    manifest(store, "s", &["us-east-1", "us-west-2"]).await?;
    let first = claim(store, "s", 100).await?;
    let second = claim(store, "s", 100).await?;
    store
        .finish_scope(first, ScopeOutcome::Complete, 110, None)
        .await?;
    store
        .finish_scope(second, ScopeOutcome::Complete, 105, None)
        .await?;
    assert_eq!(freshness(pool, "s").await?, (1, 110));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_partial_scope_when_drained_then_freshness_is_not_recorded()
-> TestResult {
    run(partial_sweep).await
}

async fn partial_sweep(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    manifest(store, "s", &["us-east-1"]).await?;
    let lease = claim(store, "s", 100).await?;
    store
        .finish_scope(lease, ScopeOutcome::Partial, 101, None)
        .await?;
    assert_eq!(freshness(pool, "s").await?, (0, 0));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_inflight_and_failed_scopes_when_drained_then_not_fresh() -> TestResult
{
    run(mixed_sweep).await
}

async fn mixed_sweep(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    manifest(store, "s", &["us-east-1", "us-west-2"]).await?;
    let first = claim(store, "s", 100).await?;
    let second = claim(store, "s", 100).await?;
    store
        .finish_scope(first, ScopeOutcome::Complete, 101, None)
        .await?;
    assert_eq!(freshness(pool, "s").await?, (0, 0));
    store
        .finish_scope(second, ScopeOutcome::Failed, 102, None)
        .await?;
    assert_eq!(freshness(pool, "s").await?, (0, 0));
    Ok(())
}

async fn manifest(store: &PgStore, sweep: &str, regions: &[&str]) -> TestResult {
    let id = SweepId::new(sweep.to_owned())?;
    store.create_sweep_manifest(&id, ACCOUNT).await?;
    let works = regions
        .iter()
        .map(|region| work(sweep, region))
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    Ok(())
}

async fn freshness(pool: &PgPool, sweep: &str) -> TestResult<(i64, i64)> {
    Ok(sqlx::query_as::<_, (i64, i64)>(
        "SELECT completed,ended_at FROM inventory.sweeps WHERE sweep_id=$1",
    )
    .bind(sweep)
    .fetch_one(pool)
    .await?)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_last_scopes_finish_concurrently_when_drained_then_sweep_completes()
-> TestResult {
    run(concurrent_drain).await
}

async fn concurrent_drain(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    for round in 0..24 {
        let sweep = format!("s{round}");
        manifest(
            store,
            &sweep,
            &["us-east-1", "us-west-2", "eu-west-1", "ap-south-1"],
        )
        .await?;
        let first = claim(store, &sweep, 100).await?;
        let second = claim(store, &sweep, 100).await?;
        let third = claim(store, &sweep, 100).await?;
        let fourth = claim(store, &sweep, 100).await?;
        tokio::try_join!(
            store.finish_scope(first, ScopeOutcome::Complete, 101, None),
            store.finish_scope(second, ScopeOutcome::Complete, 102, None),
            store.finish_scope(third, ScopeOutcome::Complete, 103, None),
            store.finish_scope(fourth, ScopeOutcome::Complete, 104, None),
        )?;
        assert_eq!(freshness(pool, &sweep).await?, (1, 104), "sweep {sweep}");
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_work_given_child_inserted_beside_last_terminal_when_drained_then_child_runs_first()
-> TestResult {
    run(child_beside_last_terminal).await
}

async fn child_beside_last_terminal(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    for round in 0..24 {
        let sweep = format!("c{round}");
        manifest(store, &sweep, &["us-east-1", "us-west-2"]).await?;
        let parent = claim(store, &sweep, 100).await?;
        let last = claim(store, &sweep, 100).await?;
        let child = work(&sweep, "eu-west-1")?;
        let expected = child.scope().clone();
        tokio::try_join!(
            store.commit_page(PageCommit {
                lease: parent,
                observations: Vec::new(),
                edges: Vec::new(),
                unresolved: Vec::new(),
                tags: Vec::new(),
                next_token: None,
                continuation_digest: None,
                children: vec![child],
                done: true,
                observed_at_ms: 101,
            }),
            store.finish_scope(last, ScopeOutcome::Complete, 102, None),
        )?;
        assert_eq!(freshness(pool, &sweep).await?, (0, 0), "sweep {sweep}");
        let lease = claim(store, &sweep, 200).await?;
        assert_eq!(lease.scope(), &expected);
        store
            .finish_scope(lease, ScopeOutcome::Complete, 201, None)
            .await?;
        assert_eq!(freshness(pool, &sweep).await?, (1, 201), "sweep {sweep}");
    }
    Ok(())
}
