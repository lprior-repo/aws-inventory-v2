use super::*;
use inventory_core::inventory::ScopeOutcome;
use inventory_engine::inventory::{
    InventoryStore, SweepPartition, SweepPlan, SweepSelection, SweepSelectionMode, WorkSpec,
};

async fn persisted_plan(
    pool: &sqlx::PgPool,
    store: &impl InventoryStore,
    sweep: &str,
) -> TestResult<Option<(String, i64, String)>> {
    let work = WorkSpec::new(
        SweepId::new(sweep.to_owned())?,
        support::work(ACCOUNT, 0)?.scope().clone(),
        None,
        Vec::new(),
    )?;
    let account = work.scope().account();
    let plan = SweepPlan::new(
        SweepSelection::from_dimensions(
            SweepSelectionMode::Full,
            account.clone(),
            SweepPartition::Aws,
            Vec::new(),
            &[],
        )?,
        *store.registry().digest(),
        [work.scope()],
    )?;
    store
        .create_sweep_manifest_with_plan(work.sweep(), account, &plan)
        .await?;
    Ok(sqlx::query_as(
        "SELECT p.selection_mode,p.planned_count,r.selection_mode \
         FROM inventory.sweep_plans p JOIN inventory.retained_sweeps r USING(sweep_id) \
         WHERE p.sweep_id=$1",
    )
    .bind(work.sweep().as_str())
    .fetch_optional(pool)
    .await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn every_store_persists_the_plan_that_authorizes_retirement() -> TestResult {
    run(async |fixture| {
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let lease = fixture.fleet(1).await?;
        let pool = &fixture.pool;
        let full = Some(("full".to_owned(), 1, "full".to_owned()));
        let direct = fixture.store.as_ref();
        check_eq!(persisted_plan(pool, direct, "direct").await?, full);
        check_eq!(persisted_plan(pool, &handle, "buffered").await?, full);
        let fleet = fixture.store.fleet_store(&lease);
        check_eq!(persisted_plan(pool, &fleet, "fleet").await?, full);
        let buffered = handle.fleet_store(&lease);
        check_eq!(
            persisted_plan(pool, &buffered, "buffered-fleet").await?,
            full
        );
        check_eq!(writer.drain(GRACE).await?.accepted_pages, 0);
        Ok(())
    })
    .await
}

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
        check!(matches!(
            direct.validate_runtime_catalog(&wrong_catalog).await,
            Err(StoreError::CatalogMismatch)
        ));
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let buffered = handle.fleet_store(&fleet);
        buffered.validate_runtime_catalog(&catalog).await?;
        check!(matches!(
            buffered.validate_runtime_catalog(&wrong_catalog).await,
            Err(StoreError::CatalogMismatch)
        ));
        check_eq!(writer.drain(GRACE).await?.accepted_pages, 0);
        check_eq!(fixture.counts().await?, (0, 0, 0, 0));
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn coordinator_takeover_rejects_old_admission_and_page_settlement() -> TestResult {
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
        check!(current.epoch() > old.epoch());
        check!(matches!(
            guarded.seed_works(&[support::work(ACCOUNT, 99)?]).await,
            Err(StoreError::FleetLeaseLost)
        ));
        check!(matches!(
            guarded.claim(work.sweep(), 100, 60_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        check!(matches!(
            guarded.claim_batch(work.sweep(), 100, 60_000, 8).await,
            Err(StoreError::FleetLeaseLost)
        ));
        check!(matches!(
            guarded.claim_with_depth(work.sweep(), 100, 60_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        check!(matches!(
            guarded.resume_sweep(work.sweep(), old.account()).await,
            Err(StoreError::FleetLeaseLost)
        ));
        let item = page(leased.clone(), 0)?.page;
        let direct = fixture.store.fleet_store(&old);
        check!(matches!(
            direct.commit_page(page(leased, 0)?.page).await,
            Err(StoreError::FleetLeaseLost)
        ));
        check!(matches!(
            guarded.commit_page(item).await,
            Err(StoreError::FleetLeaseLost)
        ));
        check_eq!(
            guarded.sweep_summary(work.sweep()).await?.complete_scopes,
            0
        );
        check_eq!(fixture.counts().await?, (0, 0, 0, 0));
        let stats = writer.drain(GRACE).await?;
        check_eq!((stats.committed_pages, stats.rejected_pages), (0, 1));
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn guarded_claims_share_the_lifecycle_fence_that_draining_commits_hold_exclusively()
-> TestResult {
    run(async |fixture| {
        let fleet = fixture.fleet(1).await?;
        let guarded = fixture.store.fleet_store(&fleet);
        guarded
            .seed_works(&[support::work(ACCOUNT, 0)?, support::work(ACCOUNT, 1)?])
            .await?;
        let sweep = SweepId::new(format!("writer-{ACCOUNT}"))?;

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
        let first = claim.await?.ok_or("work absent")?;

        let mut claiming = fixture.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock_shared(14)")
            .execute(&mut *claiming)
            .await?;
        sqlx::query("SELECT 1 FROM inventory.fleet_accounts WHERE account=$1 FOR SHARE")
            .bind(ACCOUNT)
            .execute(&mut *claiming)
            .await?;
        let second = tokio::time::timeout(GRACE, guarded.claim(&sweep, 100, 60_000))
            .await
            .map_err(|_| "claim waited behind a concurrent claim")??
            .ok_or("work absent")?;

        let pending = tokio::time::timeout(GRACE, guarded.commit_page(page(first, 0)?.page))
            .await
            .map_err(|_| "terminal commit that leaves work pending waited behind a claim")??;
        check_eq!(pending.stats.resources_inserted, 1);

        let draining = guarded.commit_page(page(second, 1)?.page);
        tokio::pin!(draining);
        tokio::select! {
            biased;
            _ = &mut draining => return Err("draining commit ignored an in-flight claim".into()),
            waiting = wait_for_lock(&fixture.pool) => waiting?,
        }
        claiming.rollback().await?;
        check_eq!(draining.await?.stats.resources_inserted, 1);
        check_eq!(guarded.sweep_summary(&sweep).await?.complete_scopes, 2);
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
        check!(matches!(
            guarded.commit_page(item.page).await,
            Err(StoreError::AccountMismatch(_, _))
        ));
        check!(matches!(
            guarded.release_lease(lease.clone()).await,
            Err(StoreError::AccountMismatch(_, _))
        ));
        check!(matches!(
            guarded
                .finish_scope(lease, ScopeOutcome::Partial, 101, None)
                .await,
            Err(StoreError::AccountMismatch(_, _))
        ));
        check_eq!(fixture.counts().await?, (0, 0, 0, 0));
        check_eq!(writer.drain(GRACE).await?.accepted_pages, 0);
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
        check!(handle.uses_store(fixture.store.as_ref()));
        check!(!handle.uses_store(&other));
        let debug = format!("{handle:?}");
        check!(!debug.contains(fixture.database.url()));
        check!(!debug.contains("postgres://"));
        check!(!debug.contains("postgresql://"));
        other.close().await;
        writer.drain(GRACE).await?;
        Ok(())
    })
    .await
}
