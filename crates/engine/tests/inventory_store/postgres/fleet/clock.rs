use super::*;
use std::time::Duration;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn coordinator_expiry_uses_database_clock_after_waiting_for_its_row_lock() -> TestResult {
    run(async |store, pool, _| {
        let old = acquire(store, 1).await?;
        let mut blocker = pool.begin().await?;
        sqlx::query(
            "UPDATE inventory.fleet_accounts SET lease_until=floor(extract(epoch FROM clock_timestamp())*1000)::bigint+200 WHERE account=$1",
        )
        .bind(ACCOUNT).execute(&mut *blocker).await?;
        let renewal = store.renew_fleet(&old, 30_000);
        let mut renewal = std::pin::pin!(renewal);
        assert!(tokio::time::timeout(Duration::from_millis(50), &mut renewal).await.is_err());
        tokio::time::sleep(Duration::from_millis(250)).await;
        blocker.commit().await?;
        assert!(matches!(renewal.await, Err(StoreError::FleetLeaseLost)));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn admission_checks_the_coordinator_after_acquiring_the_lifecycle_fence() -> TestResult {
    run(async |store, pool, _| {
        let old = acquire(store, 1).await?;
        let guarded = store.fleet_store(&old);
        let works = [work("blocked-admission", None)?];
        let mut blocker = pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(14)")
            .execute(&mut *blocker)
            .await?;
        let admission = guarded.seed_works(&works);
        let mut admission = std::pin::pin!(admission);
        assert!(
            tokio::time::timeout(Duration::from_millis(50), &mut admission)
                .await
                .is_err()
        );
        sqlx::query("UPDATE inventory.fleet_accounts SET lease_until=1 WHERE account=$1")
            .bind(ACCOUNT)
            .execute(&mut *blocker)
            .await?;
        blocker.commit().await?;
        assert!(matches!(admission.await, Err(StoreError::FleetLeaseLost)));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue")
            .fetch_one(pool)
            .await?;
        assert_eq!(count, 0);
        Ok(())
    })
    .await
}
