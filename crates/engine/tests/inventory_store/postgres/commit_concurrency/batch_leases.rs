use super::*;
use inventory_engine::inventory::{BatchCommit, StoreError};

async fn batch(store: &PgStore, sweep: &str, extra_pending: bool) -> TestResult<Vec<BatchCommit>> {
    let sweep_id = SweepId::new(sweep.into())?;
    store.create_sweep_manifest(&sweep_id, A).await?;
    let regions = ["us-east-1", "us-east-2", "us-west-2"];
    let works = regions
        .iter()
        .take(if extra_pending { 3 } else { 2 })
        .map(|region| terminal::regional_work(sweep, region))
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    let leases = store.claim_batch(&sweep_id, 100, 10_000, 2).await?;
    assert_eq!(leases.len(), 2);
    Ok(leases
        .into_iter()
        .map(|lease| BatchCommit {
            page: support::page(lease, Vec::new(), true, None, 101),
            keep_ms: None,
        })
        .collect())
}

async fn leased_keys(pool: &PgPool, sweep: &str) -> TestResult<Vec<Vec<u8>>> {
    Ok(sqlx::query_scalar(
        "SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 AND state=1 ORDER BY scope_key",
    )
    .bind(sweep)
    .fetch_all(pool)
    .await?)
}

async fn outcome_count(pool: &PgPool) -> TestResult<i64> {
    Ok(
        sqlx::query_scalar("SELECT count(*) FROM inventory.scope_outcomes")
            .fetch_one(pool)
            .await?,
    )
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn vector_fences_reject_missing_state_generation_authority_and_deadlines_before_outcomes()
-> TestResult {
    for mutation in [
        "DELETE FROM inventory.work_queue WHERE sweep_id=$1 AND scope_key=$2",
        "UPDATE inventory.work_queue SET state=0 WHERE sweep_id=$1 AND scope_key=$2",
        "UPDATE inventory.work_queue SET generation=generation+1 WHERE sweep_id=$1 AND scope_key=$2",
        "UPDATE inventory.work_queue SET authority_generation=0 WHERE sweep_id=$1 AND scope_key=$2",
        "UPDATE inventory.work_queue SET lease_until=100 WHERE sweep_id=$1 AND scope_key=$2",
        "UPDATE inventory.work_queue SET lease_until=lease_until+1 WHERE sweep_id=$1 AND scope_key=$2",
    ] {
        run(async |store, pool, _| {
            let inputs = batch(store, "vector-rejection", true).await?;
            let keys = leased_keys(pool, "vector-rejection").await?;
            let last = keys.last().ok_or("second leased key absent")?;
            sqlx::query(mutation).bind("vector-rejection").bind(last).execute(pool).await?;
            sqlx::query("CREATE FUNCTION inventory.reject_outcome_write() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'outcome write preceded complete lease validation'; END $$")
                .execute(pool).await?;
            sqlx::query("CREATE TRIGGER reject_outcome_write BEFORE INSERT ON inventory.scope_outcomes FOR EACH ROW EXECUTE FUNCTION inventory.reject_outcome_write()")
                .execute(pool).await?;
            assert!(matches!(store.commit_batch(&inputs).await, Err(StoreError::StaleLease)), "{mutation}");
            assert_eq!(outcome_count(pool).await?, 0);
            Ok(())
        }).await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn vector_lease_wait_rechecks_a_new_generation_and_same_generation_deadline() -> TestResult {
    for mutation in [
        "UPDATE inventory.work_queue SET generation=generation+1,authority_generation=authority_generation+1 WHERE sweep_id=$1 AND scope_key=$2",
        "UPDATE inventory.work_queue SET lease_until=lease_until+1 WHERE sweep_id=$1 AND scope_key=$2",
    ] {
        run(async |store, pool, _| {
            let inputs = batch(store, "vector-reread", true).await?;
            let keys = leased_keys(pool, "vector-reread").await?;
            let first = keys.first().ok_or("first leased key absent")?;
            let mut guard = pool.begin().await?;
            let blocker = pid(&mut guard).await?;
            assert_eq!(
                sqlx::query(mutation)
                    .bind("vector-reread")
                    .bind(first)
                    .execute(&mut *guard)
                    .await?
                    .rows_affected(),
                1
            );
            let driver = async {
                let observed = wait_blocked(pool, blocker, 1).await;
                guard.commit().await?;
                observed?;
                Ok::<_, Box<dyn std::error::Error>>(())
            };
            let (committed, observed) = tokio::join!(store.commit_batch(&inputs), driver);
            observed?;
            assert!(
                matches!(committed, Err(StoreError::StaleLease)),
                "{mutation}"
            );
            assert_eq!(outcome_count(pool).await?, 0);
            Ok(())
        })
        .await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn reversed_input_still_locks_the_first_canonical_lease_before_the_second() -> TestResult {
    run(async |store, pool, _| {
        let mut inputs = batch(store, "vector-order", true).await?;
        inputs.reverse();
        let keys = leased_keys(pool, "vector-order").await?;
        let first = keys.first().ok_or("first leased key absent")?;
        let second = keys.last().ok_or("second leased key absent")?;
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        sqlx::query("SELECT generation FROM inventory.work_queue WHERE sweep_id=$1 AND scope_key=$2 FOR UPDATE")
            .bind("vector-order").bind(first).fetch_one(&mut *guard).await?;
        let driver = async {
            let observed = async {
                wait_blocked(pool, blocker, 1).await?;
                let mut observer = pool.begin().await?;
                let unlocked = sqlx::query("SELECT generation FROM inventory.work_queue WHERE sweep_id=$1 AND scope_key=$2 FOR UPDATE NOWAIT")
                    .bind("vector-order").bind(second).fetch_one(&mut *observer).await;
                observer.rollback().await?;
                unlocked?;
                Ok::<_, Box<dyn std::error::Error>>(())
            }.await;
            guard.rollback().await?;
            observed
        };
        let (committed, observed) = tokio::join!(store.commit_batch(&inputs), driver);
        observed?;
        assert_eq!(committed?.len(), 2);
        assert_eq!(outcome_count(pool).await?, 2);
        let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue WHERE state<>2").fetch_one(pool).await?;
        assert_eq!(pending, 1);
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancelling_a_bulk_outcome_write_rolls_back_all_rows_and_preserves_retry_leases()
-> TestResult {
    run(async |store, pool, _| {
        let inputs = batch(store, "bulk-cancel", true).await?;
        sqlx::query("CREATE FUNCTION inventory.pause_outcome_write() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(77,701); RETURN NEW; END $$")
            .execute(pool).await?;
        sqlx::query("CREATE TRIGGER pause_outcome_write BEFORE INSERT ON inventory.scope_outcomes FOR EACH ROW EXECUTE FUNCTION inventory.pause_outcome_write()")
            .execute(pool).await?;
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(77,701)").execute(&mut *guard).await?;
        let mut writing = Box::pin(store.commit_batch(&inputs));
        let observed = tokio::select! {
            result = &mut writing => { result?; Err("bulk outcome escaped its gate".into()) },
            observed = wait_blocked(pool, blocker, 1) => observed.map(|_| ()),
        };
        drop(writing);
        guard.rollback().await?;
        observed?;
        assert_eq!(store.commit_batch(&inputs).await?.len(), 2);
        assert_eq!(outcome_count(pool).await?, 2);
        assert!(matches!(store.commit_batch(&inputs).await, Err(StoreError::StaleLease)));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn failure_in_final_drain_rolls_back_bulk_terminal_rows_and_outcomes() -> TestResult {
    run(async |store, pool, _| {
        let inputs = batch(store, "bulk-drain-rollback", false).await?;
        sqlx::query("CREATE FUNCTION inventory.reject_sweep_completion() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'late drain failure'; END $$")
            .execute(pool).await?;
        sqlx::query("CREATE TRIGGER reject_sweep_completion BEFORE UPDATE ON inventory.sweeps FOR EACH ROW EXECUTE FUNCTION inventory.reject_sweep_completion()")
            .execute(pool).await?;
        assert!(matches!(store.commit_batch(&inputs).await, Err(StoreError::Sqlite(_))));
        assert_eq!(outcome_count(pool).await?, 0);
        let active: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue WHERE state=1 AND token IS NULL AND lease_until>0")
            .fetch_one(pool).await?;
        assert_eq!(active, 2);
        sqlx::query("DROP TRIGGER reject_sweep_completion ON inventory.sweeps").execute(pool).await?;
        assert_eq!(store.commit_batch(&inputs).await?.len(), 2);
        let completed: i64 = sqlx::query_scalar("SELECT completed FROM inventory.sweeps WHERE sweep_id='bulk-drain-rollback'")
            .fetch_one(pool).await?;
        assert_eq!(completed, 1);
        Ok(())
    }).await
}
