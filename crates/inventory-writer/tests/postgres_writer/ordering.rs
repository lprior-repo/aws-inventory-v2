use super::*;
use inventory_core::inventory::ScopeOutcome;
use inventory_engine::inventory::InventoryStore;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn ticket_waits_for_postgresql_commit_not_just_queue_or_resource_write() -> TestResult {
    run(async |fixture| {
        let item = fixture
            .pages(ACCOUNT, 1)
            .await?
            .pop()
            .ok_or("page absent")?;
        let mut blocker = fixture.pool.begin().await?;
        sqlx::query("LOCK TABLE inventory.projection_outbox IN SHARE MODE")
            .execute(&mut *blocker)
            .await?;
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let ticket = handle.enqueue(item).await?;
        wait_for_lock(&fixture.pool).await?;
        assert_eq!(fixture.counts().await?, (0, 0, 0, 0));
        let waiting = ticket.wait();
        tokio::pin!(waiting);
        assert!(
            tokio::time::timeout(Duration::from_millis(20), waiting.as_mut())
                .await
                .is_err()
        );
        assert_eq!(handle.statistics().committed_pages, 0);
        assert!(handle.statistics().payload_bytes_reserved > 0);
        blocker.commit().await?;
        waiting.await?;
        assert_eq!(fixture.counts().await?, (1, 1, 1, 1));
        assert_eq!(writer.drain(GRACE).await?.committed_pages, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn cancelled_caller_page_still_commits_before_scoped_summary() -> TestResult {
    run(async |fixture| {
        let fleet = fixture.fleet(1).await?;
        let item = fixture
            .pages(ACCOUNT, 1)
            .await?
            .pop()
            .ok_or("page absent")?;
        let sweep = item.page.lease.sweep().clone();
        let mut blocker = fixture.pool.begin().await?;
        sqlx::query("LOCK TABLE inventory.projection_outbox IN SHARE MODE")
            .execute(&mut *blocker)
            .await?;
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let guarded = handle.fleet_store(&fleet);
        drop(handle.enqueue(item).await?);
        wait_for_lock(&fixture.pool).await?;
        let summary = guarded.sweep_summary(&sweep);
        tokio::pin!(summary);
        assert!(
            tokio::time::timeout(Duration::from_millis(20), summary.as_mut())
                .await
                .is_err()
        );
        assert_eq!(handle.statistics().barriers_completed, 0);
        blocker.commit().await?;
        assert_eq!(summary.await?.resources_observed, 1);
        let stats = writer.drain(GRACE).await?;
        assert_eq!(stats.committed_pages, 1);
        assert_eq!(stats.acknowledgement_receivers_dropped, 1);
        assert_eq!(stats.barriers_completed, 1);
        assert_eq!(stats.payload_bytes_reserved, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn scope_cleanup_cannot_overtake_queued_continuation() -> TestResult {
    run(async |fixture| {
        let fleet = fixture.fleet(1).await?;
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let guarded = handle.fleet_store(&fleet);
        let works = [support::work(ACCOUNT, 0)?, support::work(ACCOUNT, 1)?];
        guarded.seed_works(&works).await?;
        let pages = guarded
            .claim_batch(works.first().ok_or("work absent")?.sweep(), 100, 60_000, 2)
            .await?
            .into_iter()
            .enumerate()
            .map(|(index, lease)| page(lease, index))
            .collect::<TestResult<Vec<_>>>()?;
        assert_eq!(pages.len(), 2);
        for (mut item, finish) in pages.into_iter().zip([false, true]) {
            continuation(&mut item, b"next");
            let lease = item.page.lease.clone();
            let mut blocker = fixture.pool.begin().await?;
            sqlx::query("LOCK TABLE inventory.projection_outbox IN SHARE MODE")
                .execute(&mut *blocker)
                .await?;
            let ticket = handle.enqueue(item).await?;
            wait_for_lock(&fixture.pool).await?;
            let cleanup = async {
                if finish {
                    guarded
                        .finish_scope(lease, ScopeOutcome::Partial, 102, None)
                        .await
                        .map(|_| ())
                } else {
                    guarded.release_lease(lease).await
                }
            };
            tokio::pin!(cleanup);
            assert!(futures_util::poll!(cleanup.as_mut()).is_pending());
            blocker.commit().await?;
            ticket.wait().await?;
            assert!(matches!(cleanup.await, Err(StoreError::StaleLease)));
        }
        assert_eq!(fixture.counts().await?, (2, 2, 0, 2));
        let stats = writer.drain(GRACE).await?;
        assert_eq!(stats.committed_pages, 2);
        assert_eq!(stats.barriers_completed, 1);
        assert_eq!(stats.accepted_finishes, 1);
        assert_eq!(stats.rejected_finishes, 1);
        assert_eq!(stats.committed_finishes, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn graceful_close_settles_queued_postgresql_work_before_returning() -> TestResult {
    run(async |fixture| {
        let pages = fixture.pages(ACCOUNT, 2).await?;
        let writer = fixture.writer(32)?;
        let handle = writer.handle();
        let mut tickets = Vec::new();
        for item in pages {
            tickets.push(handle.enqueue(item).await?);
        }
        writer.close();
        let stats = writer.drain(GRACE).await?;
        for ticket in tickets {
            ticket.wait().await?;
        }
        assert_eq!(stats.committed_pages, 2);
        assert_eq!(stats.successful_batches, 1);
        assert_eq!(fixture.counts().await?, (2, 2, 2, 2));
        assert_eq!(stats.payload_bytes_reserved, 0);
        Ok(())
    })
    .await
}
