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
        check_eq!(result.stats.resources_inserted, 0);
        check_eq!(finish_stats.resources_deleted, 0);

        // A completed call is a durable acknowledgement from the writer actor.
        check_eq!(fixture.counts().await?, (0, 0, 2, 0));
        let outcomes: Vec<String> =
            sqlx::query_scalar("SELECT outcome FROM inventory.scope_outcomes ORDER BY observed_at")
                .fetch_all(&fixture.pool)
                .await?;
        check_eq!(outcomes, ["complete", "inaccessible"]);
        let summary = InventoryStore::sweep_summary(&handle, sweep).await?;
        check_eq!(summary.complete_scopes, 1);
        check_eq!(summary.inaccessible_scopes, 1);
        check_eq!(summary.work_pending, 0);

        let stats = writer.drain(GRACE).await?;
        check_eq!(stats.accepted_pages, 1);
        check_eq!(stats.committed_pages, 1);
        check_eq!(stats.accepted_finishes, 1);
        check_eq!(stats.committed_finishes, 1);
        check_eq!((stats.successful_batches, stats.max_batch_items), (1, 2));
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn buffered_fleet_store_persists_exact_expected_child_scope_evidence() -> TestResult {
    use inventory_core::inventory::{
        Kind, OperationId, ResourceId, ResourceKey, ScopeKey, ServiceId,
    };
    use std::collections::BTreeSet;
    run(async |fixture| {
        let fleet = fixture.fleet(1).await?;
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let buffered = handle.fleet_store(&fleet);
        let work = support::work(ACCOUNT, 0)?;
        InventoryStore::seed_works(&buffered, std::slice::from_ref(&work)).await?;
        let lease = InventoryStore::claim(&buffered, work.sweep(), 100, 60_000)
            .await?
            .ok_or("work absent")?;
        let parent_scope = lease.scope().clone();
        let parent = ResourceKey {
            account: parent_scope.account().clone(),
            region: parent_scope.region().clone(),
            kind: Kind::parse("AWS::Example::Kind0")?,
            id: ResourceId::parse("parent-0")?,
        };
        let child_scope = ScopeKey::new(
            parent_scope.account().clone(),
            parent_scope.region().clone(),
            ServiceId::parse("example")?,
            OperationId::parse("ListThings1")?,
            Some(parent),
        )?;
        let child = WorkSpec::new(work.sweep().clone(), child_scope.clone(), None, Vec::new())?;
        let mut page = support::page(lease, 101).page;
        page.children.push(child);
        let (result, kept) = InventoryStore::commit_page_with_expected_children(
            &buffered,
            page,
            vec![child_scope.clone()],
            None,
        )
        .await?;
        check_eq!(result.stats.resources_inserted, 0);
        check!(kept.is_none());
        let runs: Vec<(Vec<u8>, bool)> = sqlx::query_as(
            "SELECT parent_scope,complete FROM inventory.child_scope_expectation_runs",
        )
        .fetch_all(&fixture.pool)
        .await?;
        check_eq!(runs.len(), 1);
        check_eq!(
            inventory_engine::inventory::decode_scope_key(&runs[0].0)?,
            parent_scope
        );
        check!(runs[0].1);
        let children: Vec<Vec<u8>> =
            sqlx::query_scalar("SELECT child_scope FROM inventory.child_scope_expectations")
                .fetch_all(&fixture.pool)
                .await?;
        check_eq!(children.len(), 1);
        check_eq!(
            inventory_engine::inventory::decode_scope_key(&children[0])?,
            child_scope
        );
        let queued: Vec<Vec<u8>> =
            sqlx::query_scalar("SELECT scope_key FROM inventory.work_queue WHERE scope_key<>$1")
                .bind(&runs[0].0)
                .fetch_all(&fixture.pool)
                .await?;
        check_eq!(queued, children);
        check_eq!(
            InventoryStore::sweep_summary(&buffered, work.sweep())
                .await?
                .work_pending,
            1
        );
        let expected = BTreeSet::from([child_scope.clone()]);
        let actual = BTreeSet::from([inventory_engine::inventory::decode_scope_key(&children[0])?]);
        check_eq!(expected, actual);
        let stats = writer.drain(GRACE).await?;
        check_eq!((stats.accepted_pages, stats.committed_pages), (1, 1));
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
        check!(matches!(
            InventoryStore::release_lease(&handle, lease).await,
            Err(StoreError::StaleLease)
        ));
        let reclaimed = InventoryStore::claim_batch(&handle, sweep, 101, 60_000, 1)
            .await?
            .pop()
            .ok_or("released work was not claimable")?;
        check!(reclaimed.generation() > 1);
        InventoryStore::release_lease(&handle, reclaimed).await?;

        let stats = writer.drain(GRACE).await?;
        check_eq!(stats.accepted_pages, 0);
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
        check_eq!(options.max_batch_pages, 128);
        check_eq!(options.queue_pages_per_lane, options.max_batch_pages);
        check_eq!(options.lanes, defaults.lanes);
        check_eq!(options.max_pending_bytes, defaults.max_pending_bytes);
        check_eq!(options.max_batch_bytes, defaults.max_batch_bytes);
        check_eq!(options.flush_interval_us, defaults.flush_interval_us);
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
            check_eq!(ticket.wait().await?.0.stats.resources_inserted, 1);
        }
        check_eq!(fixture.counts().await?, (129, 129, 129, 129));
        let stats = writer.drain(GRACE).await?;
        check_eq!((stats.successful_batches, stats.max_batch_items), (2, 128));
        check_eq!((stats.accepted_pages, stats.committed_pages), (129, 129));
        check_eq!(stats.payload_bytes_reserved, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn empty_continuation_commits_while_a_sibling_operation_waits_for_projection() -> TestResult {
    use inventory_core::inventory::{OperationId, ScopeKey};
    let (registry, _) = support::catalog::registry(2, None)?;
    let db = Fixture::with_registry(PgWriteConfig::new(4)?, registry).await?;
    run_fixture(db, async |fixture| {
        let bulk = support::work(ACCOUNT, 1)?;
        let key = bulk.scope();
        let chain = WorkSpec::new(
            bulk.sweep().clone(),
            ScopeKey::new(
                key.account().clone(),
                key.region().clone(),
                key.service().clone(),
                OperationId::parse("ListThings1")?,
                None,
            )?,
            None,
            Vec::new(),
        )?;
        let writer =
            Writer::start_standalone(Arc::clone(&fixture.store), &[("example", "ListThings1")])?;
        let handle = writer.handle();
        let sweep = chain.sweep().clone();
        handle.seed_works(&[bulk, chain]).await?;
        let leases = handle.claim_batch(&sweep, 100, 60_000, 2).await?;
        let find = |name: &str| {
            leases
                .iter()
                .find(|l| l.scope().operation().as_str() == name)
                .cloned()
                .ok_or("missing test lease")
        };

        // These scopes normally share a lane. Hold a real writer transaction
        // open while an empty page persists its token on a separate connection.
        let mut blocker = fixture.pool.begin().await?;
        sqlx::query("LOCK TABLE inventory.projection_outbox IN SHARE MODE")
            .execute(&mut *blocker)
            .await?;
        let ticket = handle.enqueue(page(find("ListThings0")?, 1)?).await?;
        wait_for_lock(&fixture.pool).await?;
        let mut first = support::page(find("ListThings1")?, 102);
        continuation(&mut first, b"more");
        let (_, kept) =
            tokio::time::timeout(GRACE, handle.commit_page_keeping(first.page, 60_000)).await??;
        let kept = kept.ok_or("missing continued lease")?;
        let stored: Vec<u8> =
            sqlx::query_scalar("SELECT token FROM inventory.work_queue WHERE token IS NOT NULL")
                .fetch_one(&fixture.pool)
                .await?;
        if kept.token() != Some(b"more".as_slice()) || stored != b"more" {
            return Err("empty page did not durably preserve its continuation".into());
        }
        let blocked = ticket.wait();
        tokio::pin!(blocked);
        if futures_util::poll!(blocked.as_mut()).is_ready() {
            return Err("bulk write returned before the projection lock was released".into());
        }
        blocker.commit().await?;
        blocked.await?;
        handle.commit_page(support::page(kept, 103).page).await?;
        let stats = writer.drain(GRACE).await?;
        if (stats.accepted_pages, stats.committed_pages) != (3, 3)
            || fixture.counts().await? != (1, 1, 2, 1)
        {
            return Err("missing acknowledgement or incorrect durable page counts".into());
        }
        Ok(())
    })
    .await
}
