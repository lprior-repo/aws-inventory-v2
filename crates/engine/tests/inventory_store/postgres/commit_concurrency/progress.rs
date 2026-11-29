use super::*;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn ordinary_page_commits_while_another_session_holds_the_shared_compatibility_gate()
-> TestResult {
    run(async |store, pool, _| {
        let page = simple(store, "shared-gate", A).await?;
        let mut guard = pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock_shared(14,2)")
            .execute(&mut *guard)
            .await?;
        let result = tokio::time::timeout(Duration::from_secs(3), store.commit_page(page)).await;
        guard.rollback().await?;
        assert_eq!(result??.stats.resources_inserted, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn independent_account_commits_while_another_writer_waits_for_a_resource_group() -> TestResult
{
    run(async |store, pool, url| {
        let first = simple(store, "independent-a", A).await?;
        let second = simple(store, "independent-b", B).await?;
        let peer = PgStore::open(url, PgWriteConfig::default()).await?;
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        lock_group(&mut guard, A).await?;
        let driver = async {
            let result = async {
                wait_blocked(pool, blocker, 1).await?;
                let second = tokio::time::timeout(Duration::from_secs(3), peer.commit_page(second))
                    .await??;
                assert_eq!(second.stats.resources_inserted, 1);
                let visible: Vec<String> = sqlx::query_scalar(
                    "SELECT DISTINCT account FROM inventory.resources ORDER BY account",
                )
                .fetch_all(pool)
                .await?;
                assert_eq!(visible, [B]);
                Ok::<_, Box<dyn std::error::Error>>(())
            }
            .await;
            guard.rollback().await?;
            result
        };
        let (first, driver) = tokio::join!(store.commit_page(first), driver);
        peer.close().await;
        first?;
        driver?;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn two_independent_pages_reach_the_final_outbox_fence_before_either_commit() -> TestResult {
    run(async |store, pool, url| {
        let first = simple(store, "outbox-a", A).await?;
        let second = simple(store, "outbox-b", B).await?;
        let peer = PgStore::open(url, PgWriteConfig::default()).await?;
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(14,1)").execute(&mut *guard).await?;
        let driver = async {
            let result = async {
                let waiters = wait_blocked(pool, blocker, 2).await?;
                let gates: i64 = sqlx::query_scalar("SELECT count(*) FROM pg_locks WHERE pid=ANY($1) AND locktype='advisory' AND classid=14 AND objid=2 AND objsubid=2 AND granted AND mode='ShareLock'")
                    .bind(waiters).fetch_one(pool).await?;
                assert_eq!(gates, 2, "both writers must hold shared reference gates at final publication");
                let visible: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.resources").fetch_one(pool).await?;
                assert_eq!(visible, 0, "neither resource transaction is committed yet");
                Ok::<_, Box<dyn std::error::Error>>(())
            }.await;
            guard.rollback().await?;
            result
        };
        let (first, second, driver) = tokio::join!(store.commit_page(first), peer.commit_page(second), driver);
        peer.close().await;
        first?;
        second?;
        driver?;
        let counts: (i64, i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM inventory.resources),(SELECT count(*) FROM inventory.projection_outbox),(SELECT count(DISTINCT revision) FROM inventory.projection_outbox)")
            .fetch_one(pool).await?;
        assert_eq!(counts, (2, 2, 2));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn legacy_exclusive_reference_writer_fences_new_pages_before_resource_writes() -> TestResult {
    run(async |store, pool, _| {
        let page = simple(store, "legacy-exclusive", A).await?;
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(14,2)").execute(&mut *guard).await?;
        let driver = async {
            let result = async {
                let waiting = wait_blocked(pool, blocker, 1).await?;
                let group_locks: i64 = sqlx::query_scalar("SELECT count(*) FROM pg_locks WHERE pid=ANY($1) AND locktype='advisory' AND granted")
                    .bind(waiting).fetch_one(pool).await?;
                assert_eq!(group_locks, 0, "compatibility gate must precede every resource lock");
                Ok::<_, Box<dyn std::error::Error>>(())
            }.await;
            guard.rollback().await?;
            result
        };
        let (committed, driver) = tokio::join!(store.commit_page(page), driver);
        committed?;
        driver?;
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn terminal_page_keeps_exclusive_reference_fence_for_absence_and_retirement() -> TestResult {
    run(async |store, pool, _| {
        let page = page(store, "terminal-fence", A, vec![observation(A, "item", "value")?], &[], true).await?;
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        sqlx::query("SELECT pg_advisory_xact_lock_shared(14,2)").execute(&mut *guard).await?;
        let driver = async {
            let result = async {
                let waiting = wait_blocked(pool, blocker, 1).await?;
                let exclusive: i64 = sqlx::query_scalar("SELECT count(*) FROM pg_locks WHERE pid=ANY($1) AND locktype='advisory' AND classid=14 AND objid=2 AND objsubid=2 AND NOT granted AND mode='ExclusiveLock'")
                    .bind(waiting).fetch_one(pool).await?;
                assert_eq!(exclusive, 1);
                Ok::<_, Box<dyn std::error::Error>>(())
            }.await;
            guard.rollback().await?;
            result
        };
        let (committed, driver) = tokio::join!(store.commit_page(page), driver);
        committed?;
        driver?;
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn reference_fanout_above_the_lock_domain_bound_uses_exclusive_fallback() -> TestResult {
    run_with(reference_registry(true)?, async |store, pool, _| {
        let mut observations = Vec::new();
        let mut references = Vec::new();
        for index in 1..=65 {
            let account = format!("{index:012}");
            let id = format!("source-{index}");
            observations.push(observation(A, &id, &arn(&account))?);
            let mut incoming = reference(A, &account, "references")?;
            incoming.from = key(A, &id)?;
            references.push(incoming);
        }
        let mut page = page(store, "bounded-fallback", A, observations, &[], false).await?;
        page.unresolved = references;
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        sqlx::query("SELECT pg_advisory_xact_lock_shared(14,2)").execute(&mut *guard).await?;
        let driver = async {
            let result = async {
                let waiting = wait_blocked(pool, blocker, 1).await?;
                let exclusive: i64 = sqlx::query_scalar("SELECT count(*) FROM pg_locks WHERE pid=ANY($1) AND locktype='advisory' AND classid=14 AND objid=2 AND objsubid=2 AND mode='ExclusiveLock' AND NOT granted")
                    .bind(waiting).fetch_one(pool).await?;
                assert_eq!(exclusive, 1);
                Ok::<_, Box<dyn std::error::Error>>(())
            }.await;
            guard.rollback().await?;
            result
        };
        let (result, driver) = tokio::join!(store.commit_page(page), driver);
        driver?;
        assert_eq!(result?.stats.resources_inserted, 65);
        Ok(())
    }).await
}
