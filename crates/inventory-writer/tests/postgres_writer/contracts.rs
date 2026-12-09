use super::*;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn accepted_pages_share_durable_transaction_and_return_ordered_results() -> TestResult {
    run(async |fixture| {
        let pages = fixture.pages(ACCOUNT, 4).await?;
        let writer = fixture.writer(4)?;
        let handle = writer.handle();
        let mut tickets = Vec::new();
        for item in pages {
            tickets.push(handle.enqueue(item).await?);
        }
        for ticket in tickets {
            assert_eq!(ticket.wait().await?.0.stats.resources_inserted, 1);
        }
        assert_eq!(fixture.counts().await?, (4, 4, 4, 4));
        let stats = writer.drain(GRACE).await?;
        assert_eq!(stats.commit_attempts, 1);
        assert_eq!(stats.successful_batches, 1);
        assert_eq!(stats.committed_pages, 4);
        assert_eq!(stats.payload_bytes_reserved, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn buffered_copy_pages_consume_separate_staging_contents() -> TestResult {
    let config = PgWriteConfig::new(4)?.with_copy_min_rows(std::num::NonZeroUsize::MIN);
    run_config(config, async |fixture| {
        let writer = fixture.writer(3)?;
        let handle = writer.handle();
        let pages = fixture.pages(ACCOUNT, 3).await?;
        let mut tickets = Vec::new();
        for item in pages {
            tickets.push(handle.enqueue(item).await?);
        }
        for ticket in tickets {
            assert_eq!(ticket.wait().await?.0.stats.resources_inserted, 1);
        }
        assert_eq!(fixture.counts().await?, (3, 3, 3, 3));
        assert_eq!(writer.drain(GRACE).await?.commit_attempts, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn stale_member_isolated_after_atomic_rejection_preserves_valid_sibling() -> TestResult {
    run(async |fixture| {
        let mut pages = fixture.pages(ACCOUNT, 2).await?.into_iter();
        let good = pages.next().ok_or("good page absent")?;
        let stale = pages.next().ok_or("stale page absent")?;
        fixture
            .store
            .release_lease(stale.page.lease.clone())
            .await?;
        let writer = fixture.writer(2)?;
        let handle = writer.handle();
        let good = handle.enqueue(good).await?;
        let stale = handle.enqueue(stale).await?;
        assert_eq!(good.wait().await?.0.stats.resources_inserted, 1);
        assert!(matches!(stale.wait().await, Err(StoreError::StaleLease)));
        assert_eq!(fixture.counts().await?, (1, 1, 1, 1));
        let stats = writer.drain(GRACE).await?;
        assert_eq!(stats.commit_attempts, 3);
        assert_eq!(stats.fallback_batches, 1);
        assert_eq!(stats.committed_pages, 1);
        assert_eq!(stats.rejected_pages, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn late_semantic_failure_rolls_back_then_isolates_without_duplicate_publication() -> TestResult
{
    run(async |fixture| {
        let mut pages = fixture.pages(ACCOUNT, 2).await?.into_iter();
        let good = pages.next().ok_or("good page absent")?;
        let mut bad = pages.next().ok_or("bad page absent")?;
        continuation(&mut bad, b"next");
        bad.keep_ms = Some(i64::MAX);
        let writer = fixture.writer(2)?;
        let handle = writer.handle();
        let good = handle.enqueue(good).await?;
        let bad = handle.enqueue(bad).await?;
        good.wait().await?;
        assert!(matches!(
            bad.wait().await,
            Err(StoreError::Invalid("lease interval overflow"))
        ));
        assert_eq!(fixture.counts().await?, (1, 1, 1, 1));
        let stats = writer.drain(GRACE).await?;
        assert_eq!(stats.fallback_batches, 1);
        assert_eq!(stats.ambiguous_pages, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn sqlx_failure_is_conservatively_uncertain_without_singleton_retry() -> TestResult {
    run(async |fixture| {
        let pages = fixture.pages(ACCOUNT, 2).await?;
        sqlx::query(
            "CREATE FUNCTION inventory.writer_test_reject() RETURNS trigger LANGUAGE plpgsql \
            AS $$ BEGIN RAISE EXCEPTION 'fixture failure'; END $$",
        )
        .execute(&fixture.pool)
        .await?;
        sqlx::query(
            "CREATE TRIGGER writer_test_reject BEFORE INSERT ON inventory.resources \
            FOR EACH ROW EXECUTE FUNCTION inventory.writer_test_reject()",
        )
        .execute(&fixture.pool)
        .await?;
        let writer = fixture.writer(2)?;
        let handle = writer.handle();
        let mut tickets = Vec::new();
        for item in pages {
            tickets.push(handle.enqueue(item).await?);
        }
        for ticket in tickets {
            assert!(matches!(ticket.wait().await, Err(StoreError::Postgres(_))));
        }
        assert_eq!(fixture.counts().await?, (0, 0, 0, 0));
        let stats = writer.drain(GRACE).await?;
        assert_eq!(stats.commit_attempts, 1);
        assert_eq!(stats.fallback_batches, 0);
        assert_eq!(stats.ambiguous_pages, 2);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn kept_cursor_continues_through_next_buffered_page() -> TestResult {
    run(async |fixture| {
        let mut item = fixture
            .pages(ACCOUNT, 1)
            .await?
            .pop()
            .ok_or("page absent")?;
        continuation(&mut item, b"next-page");
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let (_, kept) = handle.commit_page_keeping(item.page, 10_000).await?;
        let lease = kept.ok_or("kept lease absent")?;
        assert_eq!(lease.token(), Some(b"next-page".as_slice()));
        let mut next = page(lease, 99)?;
        next.page.observed_at_ms = 102;
        assert_eq!(
            handle
                .commit_page(next.page)
                .await?
                .stats
                .resources_inserted,
            1
        );
        assert_eq!(fixture.counts().await?, (2, 2, 1, 2));
        assert_eq!(writer.drain(GRACE).await?.committed_pages, 2);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn renewed_deadline_survives_keep_and_is_returned_to_next_page() -> TestResult {
    run(async |fixture| {
        let work = support::work(ACCOUNT, 0)?;
        fixture.store.seed_works(&[work.clone()]).await?;
        let now: i64 =
            sqlx::query_scalar("SELECT (EXTRACT(EPOCH FROM clock_timestamp()) * 1000)::bigint")
                .fetch_one(&fixture.pool)
                .await?;
        let lease = fixture
            .store
            .claim(work.sweep(), now, 60_000)
            .await?
            .ok_or("work absent")?;
        let persisted = async || -> Result<i64, sqlx::Error> {
            sqlx::query_scalar("SELECT lease_until FROM inventory.work_queue")
                .fetch_one(&fixture.pool)
                .await
        };
        fixture.store.renew_lease(&lease, 120_000).await?;
        let renewed = persisted().await?;
        assert!(renewed > now + 60_001);

        let mut first = page(lease, 0)?;
        first.page.observed_at_ms = now;
        continuation(&mut first, b"first-continued");
        let (_, first_kept) = fixture.store.commit_page_keeping(first.page, 100).await?;
        assert_eq!(persisted().await?, renewed);

        // With no public deadline getter, the following page's small keep
        // interval proves it received precisely the persisted deadline.
        let mut second = page(first_kept.ok_or("first kept lease absent")?, 1)?;
        second.page.observed_at_ms = now;
        continuation(&mut second, b"second-continued");
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let (_, second_kept) = handle.commit_page_keeping(second.page, 100).await?;
        assert_eq!(persisted().await?, renewed + 1);
        assert_eq!(
            second_kept.ok_or("second kept lease absent")?.token(),
            Some(b"second-continued".as_slice())
        );
        assert_eq!(writer.drain(GRACE).await?.committed_pages, 1);
        Ok(())
    })
    .await
}
