use super::*;
use inventory_engine::inventory::{InventoryStore, StoreError};

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancellation_while_waiting_to_publish_rolls_back_data_membership_and_checkpoint()
-> TestResult {
    run(async |store, pool, _| {
        let page = simple(store, "cancel-publication", A).await?;
        let retry = support::page(page.lease.clone(), vec![observation(A, "item", "value")?],
            false, page.next_token.clone(), 101);
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(14,1)").execute(&mut *guard).await?;
        let mut writing = Box::pin(store.commit_page(page));
        let witnessed = tokio::select! {
            result = &mut writing => {
                result?;
                Err("commit escaped the held publication fence".into())
            }
            witnessed = wait_blocked(pool, blocker, 1) => witnessed.map(|_| ()),
        };
        drop(writing);
        guard.rollback().await?;
        witnessed?;
        // Reusing the pool forces SQLx to finish its cancellation rollback
        // before the same lease is admitted again.
        let result = store.commit_page(retry).await?;
        assert_eq!(result.stats.resources_inserted, 1);
        let counts: (i64, i64, i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM inventory.resources),(SELECT count(*) FROM inventory.resource_scopes),(SELECT count(*) FROM inventory.work_tokens),(SELECT count(*) FROM inventory.projection_outbox)")
            .fetch_one(pool).await?;
        assert_eq!(counts, (1, 1, 1, 1));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn failed_continuation_after_persist_discards_all_deferred_projection_keys() -> TestResult {
    run(async |store, pool, _| {
        let page = simple(store, "failed-publication", A).await?;
        assert!(matches!(store.commit_page_keeping(page, i64::MAX).await,
            Err(StoreError::Invalid("lease interval overflow"))));
        let counts: (i64, i64, i64, i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM inventory.resources),(SELECT count(*) FROM inventory.resource_facets),(SELECT count(*) FROM inventory.resource_scopes),(SELECT count(*) FROM inventory.work_tokens),(SELECT count(*) FROM inventory.projection_outbox)")
            .fetch_one(pool).await?;
        assert_eq!(counts, (0, 0, 0, 0, 0));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn repeated_token_restarts_with_exclusive_fence_and_retains_partial_authority() -> TestResult
{
    run(async |store, pool, _| {
        let first = simple(store, "repeated-exclusive", A).await?;
        let (_, lease) = store.commit_page_keeping(first, 10_000).await?;
        let repeated = support::page(lease.ok_or("kept lease missing")?,
            vec![observation(A, "second", "second")?], false, Some(b"next-page".to_vec()), 102);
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
        let (result, driver) = tokio::join!(store.commit_page_keeping(repeated, 10_000), driver);
        driver?;
        let (result, kept) = result?;
        assert!(result.repeated_token);
        assert!(kept.is_none());
        let outcome: String = sqlx::query_scalar("SELECT outcome FROM inventory.scope_outcomes WHERE sweep_id='repeated-exclusive'")
            .fetch_one(pool).await?;
        assert_eq!(outcome, "partial");
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.resources").fetch_one(pool).await?;
        assert_eq!(count, 2);
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn lease_replacement_during_group_wait_rejects_the_stale_page_without_effects() -> TestResult
{
    run(async |store, pool, _| {
        let old = simple(store, "takeover-wait", A).await?;
        let old_lease = old.lease.clone();
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        lock_group(&mut guard, A).await?;
        let driver = async {
            let result = async {
                wait_blocked(pool, blocker, 1).await?;
                store.release_lease(old_lease).await?;
                claim(store, "takeover-wait", 102).await
            }.await;
            guard.rollback().await?;
            result
        };
        let (result, current) = tokio::join!(store.commit_page(old), driver);
        assert!(matches!(result, Err(StoreError::StaleLease)));
        let counts: (i64, i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM inventory.resources),(SELECT count(*) FROM inventory.resource_scopes),(SELECT count(*) FROM inventory.projection_outbox)")
            .fetch_one(pool).await?;
        assert_eq!(counts, (0, 0, 0));
        store.commit_page(support::page(current?, vec![observation(A, "item", "current")?], true, None, 103)).await?;
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn retirement_keeps_foreign_source_and_its_other_edge_and_publishes_the_tombstone()
-> TestResult {
    run_with(cross_registry()?, async |store, pool, _| {
        super::references::graph(store).await?;
        sqlx::query("DELETE FROM inventory.projection_outbox")
            .execute(pool)
            .await?;
        for sweep in ["foreign-miss-one", "foreign-miss-two"] {
            let missing = page(store, sweep, B, Vec::new(), &[], true).await?;
            store.commit_page(missing).await?;
        }
        assert_eq!(
            endpoints(pool).await?,
            [(C.to_owned(), "target".to_owned())]
        );
        assert!(
            store
                .projection_resource(&key(A, "source")?)
                .await?
                .is_some()
        );
        assert!(
            store
                .projection_resource(&key(B, "target")?)
                .await?
                .is_none()
        );
        let pending = store.drain_projection(100).await?;
        assert!(pending.iter().any(|pending| {
            pending
                .key
                .as_ref()
                .is_some_and(|key| key.account.as_str() == A)
                && !pending.deleted
        }));
        assert!(pending.iter().any(|pending| {
            pending
                .key
                .as_ref()
                .is_some_and(|key| key.account.as_str() == B)
                && pending.deleted
        }));
        assert!(!pending.iter().any(|pending| {
            pending
                .key
                .as_ref()
                .is_some_and(|key| key.account.as_str() == C)
                && pending.deleted
        }));
        Ok(())
    })
    .await
}
