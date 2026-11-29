use super::*;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn owned_renewal_uses_the_same_expiry_and_replacement_fences() -> TestResult {
    run(async |store, pool, _| {
        let original = acquire(store, 1).await?;
        let renewal = store.fleet_renewal(&original);
        let renewed = renewal.renew(60_000).await?;
        assert_eq!(renewed.epoch(), original.epoch());
        assert_eq!(renewed.contract_hash(), original.contract_hash());
        assert!(renewed.lease_until_ms() > original.lease_until_ms());
        assert!(matches!(
            renewal.renew(29_999).await,
            Err(StoreError::Invalid(_))
        ));
        store.release_fleet(&original).await?;
        let replacement = acquire(store, 2).await?;
        assert!(matches!(
            renewal.renew(30_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        let current = store.fleet_renewal(&replacement);
        expire(pool).await?;
        assert!(matches!(
            current.renew(30_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn duplicate_acquisition_recovers_same_fence_and_renewal_keeps_old_wrapper_valid()
-> TestResult {
    run(async |store, _, _| {
        let original = acquire(store, 1).await?;
        let guarded = store.fleet_store(&original);
        assert_eq!(original, acquire(store, 1).await?);
        let renewed = store.renew_fleet(&original, 60_000).await?;
        assert_eq!(renewed.epoch(), original.epoch());
        assert!(renewed.lease_until_ms() > original.lease_until_ms());
        let sweep = SweepId::new("renewed-wrapper".to_owned())?;
        guarded
            .create_sweep_manifest(&sweep, original.account())
            .await?;
        guarded.seed_works(&[work(sweep.as_str(), None)?]).await?;
        assert!(guarded.claim(&sweep, 100, 10_000).await?.is_some());
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn simultaneous_owners_get_one_live_lease_per_account() -> TestResult {
    run(async |store, pool, _| {
        let account = AccountId::parse(ACCOUNT)?;
        let first = owner(1)?;
        let second = owner(2)?;
        let (left, right) = tokio::try_join!(
            store.claim_fleet(&account, &first, &CONTRACT, 30_000),
            store.claim_fleet(&account, &second, &CONTRACT, 30_000),
        )?;
        assert_ne!(left.is_some(), right.is_some());
        let other = store
            .claim_fleet(
                &AccountId::parse(OTHER_ACCOUNT)?,
                &second,
                &CONTRACT,
                30_000,
            )
            .await?;
        assert!(other.is_some());
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.fleet_accounts")
            .fetch_one(pool)
            .await?;
        assert_eq!(count, 2);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn same_owner_concurrent_retries_do_not_advance_epoch_twice() -> TestResult {
    run(async |store, _, _| {
        let account = AccountId::parse(ACCOUNT)?;
        let owner = owner(1)?;
        let (first, second) = tokio::try_join!(
            store.claim_fleet(&account, &owner, &CONTRACT, 30_000),
            store.claim_fleet(&account, &owner, &CONTRACT, 30_000),
        )?;
        assert_eq!(first, second);
        assert_eq!(first.ok_or("missing acquired lease")?.epoch(), 1);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn takeover_fences_stale_renewal_and_release_and_release_retries_are_idempotent() -> TestResult
{
    run(async |store, _, _| {
        let old = acquire(store, 1).await?;
        store.release_fleet(&old).await?;
        store.release_fleet(&old).await?;
        let current = acquire(store, 2).await?;
        assert!(current.epoch() > old.epoch());
        assert!(matches!(
            store.renew_fleet(&old, 30_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert!(matches!(
            store.release_fleet(&old).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert_eq!(current, acquire(store, 2).await?);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn expired_coordinator_cannot_renew_but_can_acquire_a_new_epoch() -> TestResult {
    run(async |store, pool, _| {
        let old = acquire(store, 1).await?;
        expire(pool).await?;
        assert!(matches!(
            store.renew_fleet(&old, 30_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        let current = acquire(store, 1).await?;
        assert!(current.epoch() > old.epoch());
        assert!(current.lease_until_ms() >= old.lease_until_ms());
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn invalid_lease_duration_and_epoch_overflow_never_mutate_owner() -> TestResult {
    run(async |store, pool, _| {
        let account = AccountId::parse(ACCOUNT)?;
        for duration in [i64::MIN, 0, 29_999, 3_600_001, i64::MAX] {
            assert!(matches!(store.claim_fleet(&account, &owner(1)?, &CONTRACT, duration).await, Err(StoreError::Invalid(_))));
        }
        let lease = acquire(store, 1).await?;
        assert!(matches!(store.renew_fleet(&lease, 29_999).await, Err(StoreError::Invalid(_))));
        sqlx::query("UPDATE inventory.fleet_accounts SET epoch=9223372036854775807,lease_until=0 WHERE account=$1")
            .bind(ACCOUNT).execute(pool).await?;
        assert!(matches!(store.claim_fleet(&account, &owner(2)?, &CONTRACT, 30_000).await, Err(StoreError::FleetLeaseEpochExhausted)));
        let row: (String, i64) = sqlx::query_as("SELECT owner::text,epoch FROM inventory.fleet_accounts WHERE account=$1")
            .bind(ACCOUNT).fetch_one(pool).await?;
        assert_eq!(row, (owner(1)?.as_str().to_owned(), i64::MAX));
        Ok(())
    }).await
}
