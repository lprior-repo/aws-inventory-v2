use super::*;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn takeover_rejects_every_old_admission_resume_and_claim_path() -> TestResult {
    run(async |store, pool, _| {
        let old = acquire(store, 1).await?;
        let old_store = store.fleet_store(&old);
        let sweep = admit(store, &old, "guarded").await?;
        store.release_fleet(&old).await?;
        let current = acquire(store, 2).await?;
        let other_sweep = SweepId::new("stale-manifest".to_owned())?;
        assert!(matches!(
            old_store
                .create_sweep_manifest(&other_sweep, old.account())
                .await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert!(matches!(
            old_store.seed_works(&[work("stale-seed", None)?]).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert!(matches!(
            old_store.resume_sweep(&sweep, old.account()).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert!(matches!(
            old_store.claim(&sweep, 100, 10_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert!(matches!(
            old_store.claim_batch(&sweep, 100, 10_000, 2).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert!(matches!(
            old_store.claim_with_depth(&sweep, 100, 10_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        let rows: (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM inventory.sweeps),\
             (SELECT count(*) FROM inventory.work_queue),\
             (SELECT count(*) FROM inventory.work_queue WHERE state=1)",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(rows, (1, 1, 0));
        let current_store = store.fleet_store(&current);
        current_store
            .resume_sweep(&sweep, current.account())
            .await?;
        assert!(
            current_store
                .claim_with_depth(&sweep, 100, 10_000)
                .await?
                .is_some()
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn a_fleet_capability_cannot_admit_or_resume_another_account() -> TestResult {
    run(async |store, _, _| {
        let lease = store
            .claim_fleet(
                &AccountId::parse(OTHER_ACCOUNT)?,
                &owner(1)?,
                &CONTRACT,
                30_000,
            )
            .await?
            .ok_or("missing lease")?;
        let guarded = store.fleet_store(&lease);
        let target = SweepId::new("wrong-account".to_owned())?;
        assert!(matches!(
            guarded
                .create_sweep_manifest(&target, &AccountId::parse(ACCOUNT)?)
                .await,
            Err(StoreError::AccountMismatch(_, _))
        ));
        assert!(matches!(
            guarded.seed_works(&[work(target.as_str(), None)?]).await,
            Err(StoreError::AccountMismatch(_, _))
        ));
        assert!(matches!(
            guarded
                .resume_sweep(&target, &AccountId::parse(ACCOUNT)?)
                .await,
            Err(StoreError::AccountMismatch(_, _))
        ));
        store.seed_works(&[work(target.as_str(), None)?]).await?;
        assert!(matches!(
            guarded.claim(&target, 100, 10_000).await,
            Err(StoreError::AccountMismatch(_, _))
        ));
        assert_eq!(guarded.discover_active_sweep().await?, None);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn expired_coordinator_cannot_seed_even_without_a_replacement_owner() -> TestResult {
    run(async |store, pool, _| {
        let old = acquire(store, 1).await?;
        let guarded = store.fleet_store(&old);
        expire(pool).await?;
        assert!(matches!(
            guarded
                .seed_works(&[work("expired-admission", None)?])
                .await,
            Err(StoreError::FleetLeaseLost)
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
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn a_valid_inflight_work_lease_can_drain_after_coordinator_takeover() -> TestResult {
    run(async |store, pool, _| {
        let old = acquire(store, 1).await?;
        let guarded = store.fleet_store(&old);
        let sweep = admit(store, &old, "inflight").await?;
        let now = i64::try_from(std::time::UNIX_EPOCH.elapsed()?.as_millis())?;
        let work_lease = guarded
            .claim(&sweep, now, 60_000)
            .await?
            .ok_or("missing work")?;
        expire(pool).await?;
        let current = acquire(store, 2).await?;
        assert!(matches!(
            store
                .fleet_store(&current)
                .resume_sweep(&sweep, current.account())
                .await,
            Err(StoreError::LiveLease)
        ));
        guarded
            .commit_page(support::page(
                work_lease,
                vec![support::observation("drained", "value")?],
                true,
                None,
                now,
            ))
            .await?;
        assert!(
            store
                .projection_resource(&support::resource("drained")?)
                .await?
                .is_some()
        );
        assert!(matches!(
            guarded.claim(&sweep, now, 60_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        Ok(())
    })
    .await
}
