use super::*;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn pending_work_keeps_its_contract_across_release_and_takeover() -> TestResult {
    run(async |store, pool, _| {
        let old = acquire(store, 1).await?;
        let sweep = admit(store, &old, "pending-contract").await?;
        store.release_fleet(&old).await?;
        assert!(matches!(
            store
                .claim_fleet(old.account(), &owner(2)?, &[2; 32], 30_000)
                .await,
            Err(StoreError::FleetContractMismatch)
        ));
        let current = acquire(store, 2).await?;
        let guarded = store.fleet_store(&current);
        guarded.resume_sweep(&sweep, current.account()).await?;
        let lease = guarded
            .claim(&sweep, 100, 10_000)
            .await?
            .ok_or("missing pending work")?;
        guarded
            .commit_page(support::page(lease, Vec::new(), true, None, 101))
            .await?;
        store.release_fleet(&current).await?;
        let replacement = store
            .claim_fleet(current.account(), &owner(3)?, &[2; 32], 30_000)
            .await?
            .ok_or("missing replacement")?;
        assert_eq!(replacement.contract_hash(), &[2; 32]);
        assert!(replacement.epoch() > current.epoch());
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.fleet_accounts")
            .fetch_one(pool)
            .await?;
        assert_eq!(count, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn legacy_active_work_without_a_contract_is_not_adopted() -> TestResult {
    run(async |store, pool, _| {
        store.seed_works(&[work("unknown-contract", None)?]).await?;
        assert!(matches!(
            store
                .claim_fleet(&AccountId::parse(ACCOUNT)?, &owner(1)?, &CONTRACT, 30_000)
                .await,
            Err(StoreError::FleetContractMismatch)
        ));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.fleet_accounts")
            .fetch_one(pool)
            .await?;
        assert_eq!(count, 0);
        assert!(
            store
                .claim_fleet(
                    &AccountId::parse(OTHER_ACCOUNT)?,
                    &owner(2)?,
                    &CONTRACT,
                    30_000
                )
                .await?
                .is_some()
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn live_owner_cannot_reuse_its_attempt_uuid_for_a_different_contract() -> TestResult {
    run(async |store, _, _| {
        let old = acquire(store, 1).await?;
        assert!(matches!(
            store
                .claim_fleet(old.account(), old.owner(), &[2; 32], 30_000)
                .await,
            Err(StoreError::FleetContractMismatch)
        ));
        assert_eq!(old, acquire(store, 1).await?);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn schema_fourteen_upgrade_preserves_legacy_work_without_inventing_its_contract() -> TestResult
{
    run(async |store, pool, url| {
        store.seed_works(&[work("legacy-fleet", None)?]).await?;
        sqlx::query("DROP TABLE inventory.fleet_accounts")
            .execute(pool)
            .await?;
        let reopened =
            PgStore::open(url, inventory_engine::inventory::PgWriteConfig::default()).await?;
        assert!(matches!(
            reopened
                .claim_fleet(&AccountId::parse(ACCOUNT)?, &owner(1)?, &CONTRACT, 30_000)
                .await,
            Err(StoreError::FleetContractMismatch)
        ));
        assert!(
            reopened
                .claim(&SweepId::new("legacy-fleet".to_owned())?, 100, 10_000)
                .await?
                .is_some()
        );
        reopened.close().await;
        Ok(())
    })
    .await
}
