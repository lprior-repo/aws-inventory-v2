use super::*;
use inventory_core::inventory::ScopeOutcome;
use inventory_engine::inventory::{InventoryStore, ScopeFinish};

fn finish(item: BatchCommit, outcome: ScopeOutcome, detail: &str) -> ScopeFinish {
    ScopeFinish {
        lease: item.page.lease,
        outcome,
        observed_at_ms: 101,
        detail: Some(detail.to_owned()),
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn terminal_outcomes_group_without_barriers_and_preserve_exact_details() -> TestResult {
    run(async |fixture| {
        let pages = fixture.pages(ACCOUNT, 4).await?;
        let writer = fixture.writer(4)?;
        let handle = writer.handle();
        let mut tickets = Vec::new();
        for (item, outcome) in pages.into_iter().zip([
            ScopeOutcome::Inaccessible,
            ScopeOutcome::Unsupported,
            ScopeOutcome::Partial,
            ScopeOutcome::Failed,
        ]) {
            tickets.push(
                handle
                    .enqueue_finish(finish(item, outcome, outcome.as_str()))
                    .await?,
            );
        }
        for ticket in tickets {
            assert_eq!(ticket.wait().await?.resources_deleted, 0);
        }
        let rows: Vec<(String, Option<String>)> = sqlx::query_as(
            "SELECT outcome,detail FROM inventory.scope_outcomes ORDER BY scope_key",
        )
        .fetch_all(&fixture.pool)
        .await?;
        assert_eq!(
            rows,
            ["inaccessible", "unsupported", "partial", "failed"]
                .into_iter()
                .map(|text| (text.to_owned(), Some(text.to_owned())))
                .collect::<Vec<_>>()
        );
        assert_eq!(fixture.counts().await?, (0, 0, 4, 0));
        let stats = writer.drain(GRACE).await?;
        assert_eq!((stats.accepted_pages, stats.committed_pages), (0, 0));
        assert_eq!((stats.accepted_finishes, stats.committed_finishes), (4, 4));
        assert_eq!(
            (
                stats.successful_batches,
                stats.barriers_completed,
                stats.max_batch_items
            ),
            (1, 0, 4)
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn guarded_page_and_finish_share_a_batch_and_drain_after_coordinator_takeover() -> TestResult
{
    run(async |fixture| {
        let old = fixture.fleet(1).await?;
        let writer = fixture.writer(2)?;
        let handle = writer.handle();
        let guarded = handle.fleet_store(&old);
        let works = [support::work(ACCOUNT, 0)?, support::work(ACCOUNT, 1)?];
        guarded.seed_works(&works).await?;
        let [one, two]: [WorkLease; 2] = guarded
            .claim_batch(works.first().ok_or("work absent")?.sweep(), 100, 60_000, 2)
            .await?
            .try_into()
            .map_err(|_| "two leases absent")?;
        fixture.store.release_fleet(&old).await?;
        let current = fixture.fleet(2).await?;
        assert!(current.epoch() > old.epoch());
        assert!(matches!(
            guarded.claim(one.sweep(), 100, 60_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        let (page, terminal) = tokio::join!(
            guarded.commit_page(page(one, 0)?.page),
            guarded.finish_scope(two, ScopeOutcome::Inaccessible, 101, Some("AccessDenied"))
        );
        assert_eq!(page?.stats.resources_inserted, 1);
        assert_eq!(terminal?.resources_deleted, 0);
        assert_eq!(fixture.counts().await?, (1, 1, 2, 1));
        let stats = writer.drain(GRACE).await?;
        assert_eq!(
            (
                stats.committed_pages,
                stats.committed_finishes,
                stats.successful_batches
            ),
            (1, 1, 1)
        );
        assert_eq!(stats.barriers_completed, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn a_stale_finish_rolls_back_the_group_then_isolates_valid_mixed_siblings() -> TestResult {
    run(async |fixture| {
        let mut pages = fixture.pages(ACCOUNT, 3).await?.into_iter();
        let good = pages.next().ok_or("page absent")?;
        let stale = pages.next().ok_or("finish absent")?;
        fixture
            .store
            .release_lease(stale.page.lease.clone())
            .await?;
        let last = pages.next().ok_or("finish absent")?;
        let writer = fixture.writer(3)?;
        let handle = writer.handle();
        let good = handle.enqueue(good).await?;
        let stale = handle
            .enqueue_finish(finish(stale, ScopeOutcome::Failed, "retry rejected"))
            .await?;
        let last = handle
            .enqueue_finish(finish(last, ScopeOutcome::Unsupported, "unsupported"))
            .await?;
        assert_eq!(good.wait().await?.0.stats.resources_inserted, 1);
        assert!(matches!(stale.wait().await, Err(StoreError::StaleLease)));
        last.wait().await?;
        assert_eq!(fixture.counts().await?, (1, 1, 2, 1));
        let stats = writer.drain(GRACE).await?;
        assert_eq!((stats.committed_pages, stats.rejected_pages), (1, 0));
        assert_eq!(
            (
                stats.committed_finishes,
                stats.rejected_finishes,
                stats.ambiguous_finishes
            ),
            (1, 1, 0)
        );
        assert_eq!(stats.fallback_batches, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn cancelling_a_finish_receiver_does_not_cancel_its_database_obligation() -> TestResult {
    run(async |fixture| {
        let item = fixture
            .pages(ACCOUNT, 1)
            .await?
            .pop()
            .ok_or("finish absent")?;
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let mut guard = fixture.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(14)")
            .execute(&mut *guard)
            .await?;
        let ticket = handle
            .enqueue_finish(finish(item, ScopeOutcome::Inaccessible, "AccessDenied"))
            .await?;
        wait_for_lock(&fixture.pool).await?;
        assert!(handle.statistics().payload_bytes_reserved > 0);
        drop(ticket);
        assert_eq!(handle.statistics().committed_finishes, 0);
        assert_eq!(fixture.counts().await?, (0, 0, 0, 0));
        guard.rollback().await?;
        handle.flush_account(&AccountId::parse(ACCOUNT)?).await?;
        assert_eq!(fixture.counts().await?, (0, 0, 1, 0));
        let stats = writer.drain(GRACE).await?;
        assert_eq!(
            (
                stats.accepted_finishes,
                stats.committed_finishes,
                stats.acknowledgement_receivers_dropped
            ),
            (1, 1, 1)
        );
        assert_eq!(stats.payload_bytes_reserved, 0);
        Ok(())
    })
    .await
}
