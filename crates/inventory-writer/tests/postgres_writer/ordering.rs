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
        check_eq!(fixture.counts().await?, (0, 0, 0, 0));
        let waiting = ticket.wait();
        tokio::pin!(waiting);
        check!(
            tokio::time::timeout(Duration::from_millis(20), waiting.as_mut())
                .await
                .is_err()
        );
        check_eq!(handle.statistics().committed_pages, 0);
        check!(handle.statistics().payload_bytes_reserved > 0);
        blocker.commit().await?;
        waiting.await?;
        check_eq!(fixture.counts().await?, (1, 1, 1, 1));
        check_eq!(writer.drain(GRACE).await?.committed_pages, 1);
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
        check!(
            tokio::time::timeout(Duration::from_millis(20), summary.as_mut())
                .await
                .is_err()
        );
        check_eq!(handle.statistics().barriers_completed, 0);
        blocker.commit().await?;
        check_eq!(summary.await?.resources_observed, 1);
        let stats = writer.drain(GRACE).await?;
        check_eq!(stats.committed_pages, 1);
        check_eq!(stats.acknowledgement_receivers_dropped, 1);
        check_eq!(stats.barriers_completed, 1);
        check_eq!(stats.payload_bytes_reserved, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn cancelling_buffered_expected_child_commit_preserves_durable_evidence() -> TestResult {
    run(async |fixture| {
        let fleet = fixture.fleet(1).await?;
        let item = fixture.pages(ACCOUNT, 1).await?.pop().ok_or("page absent")?;
        let parent_scope = item.page.lease.scope().clone();
        let sweep = item.page.lease.sweep().clone();
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let guarded = handle.fleet_store(&fleet);
        let mut blocker = fixture.pool.begin().await?;
        sqlx::query("LOCK TABLE inventory.projection_outbox IN SHARE MODE")
            .execute(&mut *blocker)
            .await?;
        {
            let commit = InventoryStore::commit_page_with_expected_children(
                &guarded, item.page, Vec::new(), None,
            );
            tokio::pin!(commit);
            tokio::select! {
                result = &mut commit => return Err(format!("commit completed before lock released: {}", result.is_ok()).into()),
                waiting = wait_for_lock(&fixture.pool) => waiting?,
            }
        }
        check_eq!(handle.statistics().accepted_pages, 1);
        blocker.commit().await?;
        check_eq!(InventoryStore::sweep_summary(&guarded, &sweep).await?.complete_scopes, 1);
        let runs: Vec<(Vec<u8>, bool)> = sqlx::query_as(
            "SELECT parent_scope,complete FROM inventory.child_scope_expectation_runs",
        ).fetch_all(&fixture.pool).await?;
        check_eq!(runs.len(), 1);
        check_eq!(runs[0].1, true);
        check_eq!(inventory_engine::inventory::decode_scope_key(&runs[0].0)?, parent_scope);
        let children: Vec<Vec<u8>> = sqlx::query_scalar(
            "SELECT child_scope FROM inventory.child_scope_expectations",
        ).fetch_all(&fixture.pool).await?;
        let expected = std::collections::BTreeSet::new();
        let queued: Vec<Vec<u8>> = sqlx::query_scalar(
            "SELECT scope_key FROM inventory.scope_outcomes WHERE sweep_id=$1 UNION SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1",
        ).bind(sweep.as_str()).fetch_all(&fixture.pool).await?;
        let persisted: std::collections::BTreeSet<inventory_core::inventory::ScopeKey> = queued
            .into_iter()
            .map(|key| inventory_engine::inventory::decode_scope_key(&key))
            .collect::<Result<std::collections::BTreeSet<inventory_core::inventory::ScopeKey>, _>>()?
            .into_iter()
            .filter(|scope| scope.parent().is_some())
            .collect();
        check_eq!(persisted, expected);
        check!(children.is_empty());
        let stats = writer.drain(GRACE).await?;
        check_eq!((stats.accepted_pages, stats.committed_pages), (1, 1));
        check_eq!(stats.acknowledgement_receivers_dropped, 1);
        check_eq!(stats.barriers_completed, 1);
        Ok(())
    }).await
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
        check_eq!(pages.len(), 2);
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
            check!(futures_util::poll!(cleanup.as_mut()).is_pending());
            blocker.commit().await?;
            ticket.wait().await?;
            check!(matches!(cleanup.await, Err(StoreError::StaleLease)));
        }
        check_eq!(fixture.counts().await?, (2, 2, 0, 2));
        let stats = writer.drain(GRACE).await?;
        check_eq!(stats.committed_pages, 2);
        check_eq!(stats.barriers_completed, 1);
        check_eq!(stats.accepted_finishes, 1);
        check_eq!(stats.rejected_finishes, 1);
        check_eq!(stats.committed_finishes, 0);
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
        check_eq!(stats.committed_pages, 2);
        check_eq!(stats.successful_batches, 1);
        check_eq!(fixture.counts().await?, (2, 2, 2, 2));
        check_eq!(stats.payload_bytes_reserved, 0);
        Ok(())
    })
    .await
}
