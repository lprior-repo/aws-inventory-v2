use super::*;
use inventory_core::inventory::ScopeOutcome;
use inventory_engine::inventory::{InventoryStore, WorkSpec};

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn inventory_store_handle_claims_commits_and_finishes_with_durable_ack() -> TestResult {
    run(async |fixture| {
        let writer = fixture.writer(2)?;
        let handle = writer.handle();
        let works = [support::work(ACCOUNT, 0)?, support::work(ACCOUNT, 1)?];

        InventoryStore::seed_works(&handle, &works).await?;
        let sweep = works.first().ok_or("work absent")?.sweep();
        let [page_lease, finish_lease]: [WorkLease; 2] =
            InventoryStore::claim_batch(&handle, sweep, 100, 60_000, 2)
                .await?
                .try_into()
                .map_err(|_| "two leases absent")?;

        let page = InventoryStore::commit_page(&handle, support::page(page_lease, 101).page);
        let finish = InventoryStore::finish_scope(
            &handle,
            finish_lease,
            ScopeOutcome::Inaccessible,
            102,
            Some("AccessDenied"),
        );
        let (result, finish_stats) = tokio::try_join!(page, finish)?;
        assert_eq!(result.stats.resources_inserted, 0);
        assert_eq!(finish_stats.resources_deleted, 0);

        // A completed call is a durable acknowledgement from the writer actor.
        assert_eq!(fixture.counts().await?, (0, 0, 2, 0));
        let outcomes: Vec<String> =
            sqlx::query_scalar("SELECT outcome FROM inventory.scope_outcomes ORDER BY observed_at")
                .fetch_all(&fixture.pool)
                .await?;
        assert_eq!(outcomes, ["complete", "inaccessible"]);
        let summary = InventoryStore::sweep_summary(&handle, sweep).await?;
        assert_eq!(summary.complete_scopes, 1);
        assert_eq!(summary.inaccessible_scopes, 1);
        assert_eq!(summary.work_pending, 0);

        let stats = writer.drain(GRACE).await?;
        assert_eq!(stats.accepted_pages, 1);
        assert_eq!(stats.committed_pages, 1);
        assert_eq!(stats.accepted_finishes, 1);
        assert_eq!(stats.committed_finishes, 1);
        assert_eq!((stats.successful_batches, stats.max_batch_items), (1, 2));
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn inventory_store_handle_release_fences_old_lease_generation() -> TestResult {
    run(async |fixture| {
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let works: [WorkSpec; 1] = [support::work(ACCOUNT, 0)?];
        InventoryStore::seed_works(&handle, &works).await?;
        let sweep = works.first().ok_or("work absent")?.sweep();
        let lease = InventoryStore::claim_batch(&handle, sweep, 100, 60_000, 1)
            .await?
            .pop()
            .ok_or("lease absent")?;
        InventoryStore::release_lease(&handle, lease.clone()).await?;
        assert!(matches!(
            InventoryStore::release_lease(&handle, lease).await,
            Err(StoreError::StaleLease)
        ));
        let reclaimed = InventoryStore::claim_batch(&handle, sweep, 101, 60_000, 1)
            .await?
            .pop()
            .ok_or("released work was not claimable")?;
        assert!(reclaimed.generation() > 1);
        InventoryStore::release_lease(&handle, reclaimed).await?;

        let stats = writer.drain(GRACE).await?;
        assert_eq!(stats.accepted_pages, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn standalone_full_lane_and_tail_preserve_every_durable_result() -> TestResult {
    run(async |fixture| {
        let options = WriterOptions::standalone().validate()?;
        let defaults = WriterOptions::default();
        assert_eq!(options.max_batch_pages, 128);
        assert_eq!(options.queue_pages_per_lane, options.max_batch_pages);
        assert_eq!(options.lanes, defaults.lanes);
        assert_eq!(options.max_pending_bytes, defaults.max_pending_bytes);
        assert_eq!(options.max_batch_bytes, defaults.max_batch_bytes);
        assert_eq!(options.flush_interval_us, defaults.flush_interval_us);
        // Keep all pages on one lane and let the barrier flush the tail
        // without depending on how the fixture's scope keys are hashed.
        let pages = fixture.pages(ACCOUNT, 129).await?;
        let writer = Writer::start(
            Arc::clone(&fixture.store),
            WriterOptions {
                lanes: 1,
                flush_interval_us: 1_000_000,
                ..options
            },
        )?;
        let handle = writer.handle();
        let mut tickets = Vec::new();
        for item in pages {
            tickets.push(handle.enqueue(item).await?);
        }
        handle.flush().await?;
        for ticket in tickets {
            assert_eq!(ticket.wait().await?.0.stats.resources_inserted, 1);
        }
        assert_eq!(fixture.counts().await?, (129, 129, 129, 129));
        let stats = writer.drain(GRACE).await?;
        assert_eq!((stats.successful_batches, stats.max_batch_items), (2, 128));
        assert_eq!((stats.accepted_pages, stats.committed_pages), (129, 129));
        assert_eq!(stats.payload_bytes_reserved, 0);
        Ok(())
    })
    .await
}
