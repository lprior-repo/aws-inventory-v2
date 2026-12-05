use super::*;
use inventory_core::inventory::ScopeOutcome;
use inventory_engine::inventory::InventoryStore;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn runtime_catalog_validation_survives_fleet_and_writer_wrappers() -> TestResult {
    use inventory_core::catalog::runtime::RuntimeCatalog;

    run(async |fixture| {
        let (_, bytes) = support::catalog::registry(1, None)?;
        let (_, wrong_bytes) = support::catalog::registry(1, Some("different_table"))?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let wrong_catalog = RuntimeCatalog::from_bytes(&wrong_bytes)?;
        let fleet = fixture.fleet(1).await?;
        let direct = fixture.store.fleet_store(&fleet);
        direct.validate_runtime_catalog(&catalog).await?;
        assert!(matches!(
            direct.validate_runtime_catalog(&wrong_catalog).await,
            Err(StoreError::CatalogMismatch)
        ));
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let buffered = handle.fleet_store(&fleet);
        buffered.validate_runtime_catalog(&catalog).await?;
        assert!(matches!(
            buffered.validate_runtime_catalog(&wrong_catalog).await,
            Err(StoreError::CatalogMismatch)
        ));
        assert_eq!(writer.drain(GRACE).await?.accepted_pages, 0);
        assert_eq!(fixture.counts().await?, (0, 0, 0, 0));
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn coordinator_takeover_fences_admission_but_allows_previously_leased_page_to_drain()
-> TestResult {
    run(async |fixture| {
        let old = fixture.fleet(1).await?;
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let guarded = handle.fleet_store(&old);
        let work = support::work(ACCOUNT, 0)?;
        guarded.seed_works(std::slice::from_ref(&work)).await?;
        let leased = guarded
            .claim(work.sweep(), 100, 60_000)
            .await?
            .ok_or("work absent")?;
        fixture.store.release_fleet(&old).await?;
        let current = fixture.fleet(2).await?;
        assert!(current.epoch() > old.epoch());
        assert!(matches!(
            guarded.seed_works(&[support::work(ACCOUNT, 99)?]).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert!(matches!(
            guarded.claim(work.sweep(), 100, 60_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert!(matches!(
            guarded.claim_batch(work.sweep(), 100, 60_000, 8).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert!(matches!(
            guarded.claim_with_depth(work.sweep(), 100, 60_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert!(matches!(
            guarded.resume_sweep(work.sweep(), old.account()).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert_eq!(
            guarded
                .commit_page(page(leased, 0)?.page)
                .await?
                .stats
                .resources_inserted,
            1
        );
        assert_eq!(
            guarded.sweep_summary(work.sweep()).await?.complete_scopes,
            1
        );
        assert_eq!(fixture.counts().await?, (1, 1, 1, 1));
        assert_eq!(writer.drain(GRACE).await?.committed_pages, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn guarded_claims_share_the_lifecycle_fence_that_terminal_commits_hold_exclusively()
-> TestResult {
    run(async |fixture| {
        let fleet = fixture.fleet(1).await?;
        let guarded = fixture.store.fleet_store(&fleet);
        guarded
            .seed_works(&[support::work(ACCOUNT, 0)?, support::work(ACCOUNT, 1)?])
            .await?;
        let sweep = SweepId::new(format!("writer-{ACCOUNT}"))?;

        let mut claiming = fixture.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock_shared(14)")
            .execute(&mut *claiming)
            .await?;
        sqlx::query("SELECT 1 FROM inventory.fleet_accounts WHERE account=$1 FOR SHARE")
            .bind(ACCOUNT)
            .execute(&mut *claiming)
            .await?;
        let leased = tokio::time::timeout(GRACE, guarded.claim(&sweep, 100, 60_000))
            .await
            .map_err(|_| "claim waited behind a concurrent claim")??
            .ok_or("work absent")?;

        let terminal = guarded.commit_page(page(leased, 0)?.page);
        tokio::pin!(terminal);
        tokio::select! {
            biased;
            _ = &mut terminal => return Err("terminal commit ignored an in-flight claim".into()),
            waiting = wait_for_lock(&fixture.pool) => waiting?,
        }
        claiming.rollback().await?;
        assert_eq!(terminal.await?.stats.resources_inserted, 1);

        let mut transition = fixture.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(14)")
            .execute(&mut *transition)
            .await?;
        let claim = guarded.claim(&sweep, 100, 60_000);
        tokio::pin!(claim);
        tokio::select! {
            biased;
            _ = &mut claim => return Err("claim ignored an in-flight lifecycle transition".into()),
            waiting = wait_for_lock(&fixture.pool) => waiting?,
        }
        transition.rollback().await?;
        assert!(claim.await?.is_some());
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn wrapper_rejects_foreign_account_before_queueing_or_cleanup() -> TestResult {
    run(async |fixture| {
        let fleet = fixture.fleet(1).await?;
        let item = fixture
            .pages("999999999999", 1)
            .await?
            .pop()
            .ok_or("page absent")?;
        let lease = item.page.lease.clone();
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let guarded = handle.fleet_store(&fleet);
        assert!(matches!(
            guarded.commit_page(item.page).await,
            Err(StoreError::AccountMismatch(_, _))
        ));
        assert!(matches!(
            guarded.release_lease(lease.clone()).await,
            Err(StoreError::AccountMismatch(_, _))
        ));
        assert!(matches!(
            guarded
                .finish_scope(lease, ScopeOutcome::Partial, 101, None)
                .await,
            Err(StoreError::AccountMismatch(_, _))
        ));
        assert_eq!(fixture.counts().await?, (0, 0, 0, 0));
        assert_eq!(writer.drain(GRACE).await?.accepted_pages, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn handle_identifies_exact_pool_owner_and_debug_redacts_database_url() -> TestResult {
    run(async |fixture| {
        let other =
            super::catalog_store::open_store(fixture.database.url(), PgWriteConfig::new(2)?)
                .await?;
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        assert!(handle.uses_store(fixture.store.as_ref()));
        assert!(!handle.uses_store(&other));
        let debug = format!("{handle:?}");
        assert!(!debug.contains(fixture.database.url()));
        assert!(!debug.contains("postgres://"));
        assert!(!debug.contains("postgresql://"));
        other.close().await;
        writer.drain(GRACE).await?;
        Ok(())
    })
    .await
}
