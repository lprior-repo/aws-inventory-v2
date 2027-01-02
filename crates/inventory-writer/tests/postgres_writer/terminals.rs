use super::*;
use inventory_core::inventory::ScopeOutcome;
use inventory_engine::inventory::{InventoryStore, ScopeFinish, WorkCommit, WorkCommitResult};

fn finish(item: BatchCommit, outcome: ScopeOutcome, detail: &str) -> ScopeFinish {
    ScopeFinish {
        lease: item.page.lease,
        outcome,
        observed_at_ms: 101,
        detail: Some(detail.to_owned()),
        carry_forward: None,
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
            check_eq!(ticket.wait().await?.resources_deleted, 0);
        }
        let rows: Vec<(String, Option<String>)> =
            sqlx::query_as("SELECT outcome,detail FROM inventory.scope_outcomes ORDER BY outcome")
                .fetch_all(&fixture.pool)
                .await?;
        check_eq!(
            rows,
            ["failed", "inaccessible", "partial", "unsupported"]
                .into_iter()
                .map(|text| (text.to_owned(), Some(text.to_owned())))
                .collect::<Vec<_>>()
        );
        check_eq!(fixture.counts().await?, (0, 0, 4, 0));
        let stats = writer.drain(GRACE).await?;
        check_eq!((stats.accepted_pages, stats.committed_pages), (0, 0));
        check_eq!((stats.accepted_finishes, stats.committed_finishes), (4, 4));
        check_eq!(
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
async fn guarded_page_and_finish_share_a_batch_with_live_coordinator() -> TestResult {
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
        let (page, terminal) = tokio::join!(
            guarded.commit_page(page(one, 0)?.page),
            guarded.finish_scope(two, ScopeOutcome::Inaccessible, 101, Some("AccessDenied"))
        );
        check_eq!(page?.stats.resources_inserted, 1);
        check_eq!(terminal?.resources_deleted, 0);
        check_eq!(fixture.counts().await?, (1, 1, 2, 1));
        let stats = writer.drain(GRACE).await?;
        check_eq!(
            (
                stats.committed_pages,
                stats.committed_finishes,
                stats.successful_batches
            ),
            (1, 1, 1)
        );
        check_eq!(stats.barriers_completed, 0);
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
        let resolved_good = handle.enqueue(good).await?;
        let inner_stale = handle
            .enqueue_finish(finish(stale, ScopeOutcome::Failed, "retry rejected"))
            .await?;
        let inner_last = handle
            .enqueue_finish(finish(last, ScopeOutcome::Unsupported, "unsupported"))
            .await?;
        check_eq!(resolved_good.wait().await?.0.stats.resources_inserted, 1);
        check!(matches!(
            inner_stale.wait().await,
            Err(StoreError::StaleLease)
        ));
        inner_last.wait().await?;
        check_eq!(fixture.counts().await?, (1, 1, 2, 1));
        let stats = writer.drain(GRACE).await?;
        check_eq!((stats.committed_pages, stats.rejected_pages), (1, 0));
        check_eq!(
            (
                stats.committed_finishes,
                stats.rejected_finishes,
                stats.ambiguous_finishes
            ),
            (1, 1, 0)
        );
        check_eq!(stats.fallback_batches, 1);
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
        check!(handle.statistics().payload_bytes_reserved > 0);
        drop(ticket);
        check_eq!(handle.statistics().committed_finishes, 0);
        check_eq!(fixture.counts().await?, (0, 0, 0, 0));
        guard.rollback().await?;
        handle.flush().await?;
        check_eq!(fixture.counts().await?, (0, 0, 1, 0));
        let stats = writer.drain(GRACE).await?;
        check_eq!(
            (
                stats.accepted_finishes,
                stats.committed_finishes,
                stats.acknowledgement_receivers_dropped
            ),
            (1, 1, 1)
        );
        check_eq!(stats.payload_bytes_reserved, 0);
        Ok(())
    })
    .await
}

async fn mixed_terminal_batch(fixture: &Fixture) -> TestResult<Vec<WorkCommit>> {
    let mut pages = fixture.pages(ACCOUNT, 6).await?.into_iter();
    let mut before = pages.next().ok_or("missing first terminal page")?;
    let complete = pages.next().ok_or("missing complete finish")?;
    let barrier = pages.next().ok_or("missing populated page")?;
    let mut after = pages.next().ok_or("missing second terminal page")?;
    let inaccessible = pages.next().ok_or("missing inaccessible finish")?;
    let mut last = pages.next().ok_or("missing final terminal page")?;
    for item in [&mut before, &mut after, &mut last] {
        item.page.observations.clear();
    }
    Ok(vec![
        WorkCommit::Page(before),
        WorkCommit::Finish(finish(complete, ScopeOutcome::Complete, "complete")),
        WorkCommit::Page(barrier),
        WorkCommit::Page(after),
        WorkCommit::Finish(finish(inaccessible, ScopeOutcome::Inaccessible, "denied")),
        WorkCommit::Page(last),
    ])
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn durable_mixed_batch_flushes_only_adjacent_queue_transitions() -> TestResult {
    run(async |fixture| {
        let batch = mixed_terminal_batch(fixture).await?;
        sqlx::query(
            "CREATE TABLE inventory.writer_test_flushes             (position bigint GENERATED ALWAYS AS IDENTITY, settled bigint NOT NULL)",
        )
        .execute(&fixture.pool)
        .await?;
        sqlx::query(
            "CREATE FUNCTION inventory.writer_test_flush() RETURNS trigger LANGUAGE plpgsql             AS $$ BEGIN INSERT INTO inventory.writer_test_flushes(settled)                 SELECT count(*) FROM settled_rows WHERE state=2; RETURN NULL; END $$",
        )
        .execute(&fixture.pool)
        .await?;
        sqlx::query(
            "CREATE TRIGGER writer_test_flush AFTER UPDATE ON inventory.work_queue             REFERENCING NEW TABLE AS settled_rows FOR EACH STATEMENT             EXECUTE FUNCTION inventory.writer_test_flush()",
        )
        .execute(&fixture.pool)
        .await?;
        let receipts = fixture
            .store
            .commit_work_batch(batch)
            .await
            .map_err(|failure| failure.into_parts().1)?;
        let expected = [(false, 0), (true, 0), (false, 1), (false, 0), (true, 0), (false, 0)];
        let mut actual = Vec::with_capacity(receipts.len());
        for receipt in &receipts {
            actual.push(match receipt {
                WorkCommitResult::Page { result, kept } => {
                    check!(kept.is_none());
                    check!(!result.repeated_token);
                    check!(result.next_generation.is_none());
                    (false, result.stats.resources_inserted)
                }
                WorkCommitResult::Finish(stats) => (true, stats.resources_inserted),
            });
        }
        check_eq!(actual, expected);
        let groups = sqlx::query_scalar::<_, i64>(
            "SELECT settled FROM inventory.writer_test_flushes WHERE settled>0 ORDER BY position",
        )
        .fetch_all(&fixture.pool)
        .await?;
        check_eq!(groups, [2, 1, 3]);
        let rows: Vec<(String, i64, Option<String>, i64)> = sqlx::query_as(
            "SELECT s.outcome,s.observed_at,s.detail,w.last_complete FROM inventory.scope_outcomes s             JOIN inventory.work_queue w USING(sweep_id,scope_key)             WHERE w.state=2 AND w.lease_until=0 AND w.token IS NULL ORDER BY w.scope_key",
        )
        .fetch_all(&fixture.pool)
        .await?;
        check_eq!(rows.len(), 6);
        let denied = |row: &(String, i64, Option<String>, i64)| {
            row.0 == "inaccessible" && row.1 == 101 && row.2.as_deref() == Some("denied") && row.3 == -1
        };
        let complete = |row: &(String, i64, Option<String>, i64)| {
            row.0 == "complete" && row.1 == 101 && row.2.as_deref() == Some("complete")
                && row.3 == 101
        };
        check_eq!(rows.iter().filter(|row| denied(row)).count(), 1);
        check_eq!(rows.iter().filter(|row| complete(row)).count(), 1);
        check_eq!(rows.iter().filter(|row| row.0 == "complete" && row.1 == 101 && row.2.is_none() && row.3 == -1).count(), 4);
        check_eq!(fixture.counts().await?, (1, 1, 6, 1));
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn durable_mixed_batch_late_resource_failure_rolls_back_prior_queue_flush() -> TestResult {
    run(async |fixture| {
        let batch = mixed_terminal_batch(fixture).await?;
        sqlx::query(
            "CREATE FUNCTION inventory.writer_test_reject_mixed() RETURNS trigger LANGUAGE plpgsql             AS $$ BEGIN                 IF (SELECT count(*) FROM inventory.work_queue WHERE state=2) <> 2 THEN                     RAISE EXCEPTION 'prior queue run not flushed before populated page';                 END IF;                 RAISE EXCEPTION 'reject after prior queue flush';             END $$",
        )
        .execute(&fixture.pool)
        .await?;
        sqlx::query(
            "CREATE TRIGGER writer_test_reject_mixed BEFORE INSERT ON inventory.resources             FOR EACH ROW EXECUTE FUNCTION inventory.writer_test_reject_mixed()",
        )
        .execute(&fixture.pool)
        .await?;
        let failure = match fixture.store.commit_work_batch(batch).await {
            Ok(_) => return Err("expected late SQL rejection".into()),
            Err(failure) => failure,
        };
        let (items, error) = failure.into_parts();
        check_eq!(items.len(), 6);
        let StoreError::Postgres(sqlx::Error::Database(database_error)) = error else {
            return Err("expected database error".into());
        };
        check_eq!(database_error.message(), "reject after prior queue flush");
        check_eq!(fixture.counts().await?, (0, 0, 0, 0));
        let scope_outcomes: i64 =
            sqlx::query_scalar("SELECT count(*) FROM inventory.scope_outcomes")
                .fetch_one(&fixture.pool)
                .await?;
        check_eq!(scope_outcomes, 0);
        let still_leased: i64 =
            sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue WHERE state=1")
                .fetch_one(&fixture.pool)
                .await?;
        check_eq!(still_leased, 6);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn durable_mixed_batch_preserves_resumed_tokens_and_continuation_barrier() -> TestResult {
    run(async |fixture| {
        let mut pages = fixture.pages(ACCOUNT, 5).await?.into_iter();
        let deadlines: Vec<i64> = sqlx::query_scalar(
            "SELECT DISTINCT lease_until FROM inventory.work_queue WHERE state=1",
        )
        .fetch_all(&fixture.pool)
        .await?;
        let [claimed_deadline]: [i64; 1] = deadlines.try_into().map_err(|_| "expected one claim deadline")?;
        let kept_deadline = claimed_deadline
            .checked_add(1)
            .ok_or("claim deadline overflow in fixture")?
            .max(90_112);

        let mut resume_page = support::page(pages.next().ok_or("resume page absent")?.page.lease, 101);
        let mut resume_finish = support::page(pages.next().ok_or("resume finish absent")?.page.lease, 101);
        continuation(&mut resume_page, b"page-old");
        continuation(&mut resume_finish, b"finish-old");
        let (_, page_lease) = fixture.store.commit_page_keeping(resume_page.page, 80_000).await?;
        let (_, finish_lease) = fixture.store.commit_page_keeping(resume_finish.page, 80_000).await?;
        let resolved_page_lease = page_lease.ok_or("previous page token not retained")?;
        let resolved_finish_lease = finish_lease.ok_or("previous finish token not retained")?;
        check_eq!(resolved_page_lease.token(), Some(b"page-old".as_slice()));
        check_eq!(resolved_finish_lease.token(), Some(b"finish-old".as_slice()));

        let mut barrier = support::page(pages.next().ok_or("barrier absent")?.page.lease, 112);
        let barrier_generation = barrier.page.lease.generation();
        continuation(&mut barrier, b"barrier-next");
        barrier.keep_ms = Some(90_000);
        let mut first_finish = finish(support::page(resolved_finish_lease, 111), ScopeOutcome::Complete, "resumed");
        first_finish.observed_at_ms = 111;
        let mut tail_finish = finish(pages.next().ok_or("tail finish absent")?, ScopeOutcome::Inaccessible, "tail");
        tail_finish.observed_at_ms = 114;
        let tail_page = support::page(pages.next().ok_or("tail page absent")?.page.lease, 113);

        sqlx::query("CREATE TABLE inventory.writer_test_phases                      (position bigint GENERATED ALWAYS AS IDENTITY, states bigint[] NOT NULL)")
            .execute(&fixture.pool).await?;
        sqlx::query(
            "CREATE FUNCTION inventory.writer_test_phase() RETURNS trigger LANGUAGE plpgsql             AS $$ BEGIN INSERT INTO inventory.writer_test_phases(states)             SELECT array_agg(state ORDER BY state) FROM updated_rows HAVING count(*)>0; RETURN NULL; END $$",
        ).execute(&fixture.pool).await?;
        sqlx::query(
            "CREATE TRIGGER writer_test_phase AFTER UPDATE ON inventory.work_queue             REFERENCING NEW TABLE AS updated_rows FOR EACH STATEMENT EXECUTE FUNCTION inventory.writer_test_phase()",
        ).execute(&fixture.pool).await?;

        let receipts = fixture.store.commit_work_batch(vec![
            WorkCommit::Page(support::page(resolved_page_lease, 110)),
            WorkCommit::Finish(first_finish),
            WorkCommit::Page(barrier),
            WorkCommit::Page(tail_page),
            WorkCommit::Finish(tail_finish),
        ]).await.map_err(|failure| failure.into_parts().1)?;
        let [first, prior_finish, continued, tail, last_finish]: [WorkCommitResult; 5] =
            receipts.try_into().map_err(|_| "expected five ordered receipts")?;
        for receipt in [first, tail] {
            let WorkCommitResult::Page { result, kept: None } = receipt else {
                return Err("terminal page returned a nonterminal receipt".into());
            };
            check!(result.next_generation.is_none());
            check!(!result.repeated_token);
        }
        check!(matches!(prior_finish, WorkCommitResult::Finish(_)));
        check!(matches!(last_finish, WorkCommitResult::Finish(_)));
        let WorkCommitResult::Page { result, kept: Some(lease) } = continued else {
            return Err("continuing page lost its lease".into());
        };
        check_eq!(result.next_generation, Some(barrier_generation));
        check!(!result.repeated_token);
        check_eq!(lease.token(), Some(b"barrier-next".as_slice()));
        let states: Vec<Vec<i64>> = sqlx::query_scalar(
            "SELECT states FROM inventory.writer_test_phases ORDER BY position",
        ).fetch_all(&fixture.pool).await?;
        check_eq!(states, [vec![2, 2], vec![1], vec![2, 2]]);

        type SettledScope = (i64, String, Option<Vec<u8>>, i64, i64);
        let rows: Vec<SettledScope> = sqlx::query_as(
            "SELECT o.observed_at,o.outcome,w.token,w.last_complete,w.lease_until             FROM inventory.scope_outcomes o JOIN inventory.work_queue w USING(sweep_id,scope_key)             WHERE w.state=2 ORDER BY o.observed_at",
        ).fetch_all(&fixture.pool).await?;
        check_eq!(rows, [
            (110, "complete".into(), None, -1, 0),
            (111, "complete".into(), Some(b"finish-old".to_vec()), 111, 0),
            (113, "complete".into(), None, -1, 0),
            (114, "inaccessible".into(), None, -1, 0),
        ]);
        let live: (i64, i64, i64, bool) = sqlx::query_as(
            "SELECT w.generation,w.lease_until,w.last_complete, o.scope_key IS NULL             FROM inventory.work_queue w LEFT JOIN inventory.scope_outcomes o USING(sweep_id,scope_key)             WHERE w.state=1 AND w.token=$1",
        ).bind(b"barrier-next".as_slice()).fetch_one(&fixture.pool).await?;
        check_eq!(live, (barrier_generation, kept_deadline, -1, true));
        let mut expected: Vec<Vec<u8>> = [b"page-old".as_slice(), b"finish-old", b"barrier-next"]
            .into_iter()
            .map(|token| sha2::Sha256::digest(token).to_vec())
            .collect();
        expected.sort();
        let history = || sqlx::query_scalar::<_, Vec<u8>>(
            "SELECT digest FROM inventory.work_tokens ORDER BY digest",
        ).fetch_all(&fixture.pool);
        check_eq!(history().await?, expected);

        let mut repeat = support::page(*lease, 115);
        continuation(&mut repeat, b"barrier-next");
        let (duplicate, kept) = fixture.store.commit_page_keeping(repeat.page, 90_000).await?;
        check!(duplicate.repeated_token);
        check!(duplicate.next_generation.is_none());
        check!(kept.is_none());
        check_eq!(history().await?, expected);
        let repeated: (String, i64, Option<Vec<u8>>, i64) = sqlx::query_as(
            "SELECT o.outcome,w.state,w.token,w.lease_until             FROM inventory.scope_outcomes o JOIN inventory.work_queue w USING(sweep_id,scope_key)             WHERE o.observed_at=115",
        ).fetch_one(&fixture.pool).await?;
        check_eq!(repeated, ("partial".into(), 2, None, 0));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn durable_mixed_batch_keeps_dedicated_tag_finish_as_an_ordered_barrier() -> TestResult {
    exercise_dedicated_tag_barrier(false).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn durable_mixed_batch_rolls_back_when_dedicated_tag_finish_fails() -> TestResult {
    exercise_dedicated_tag_barrier(true).await
}

async fn exercise_dedicated_tag_barrier(reject: bool) -> TestResult {
    use inventory_core::inventory::{
        OperationId, ScopeKey, ServiceId, Tag, TagCoverage, TagObservation,
    };
    use inventory_engine::inventory::WorkSpec;

    let fixture =
        Fixture::with_registry(PgWriteConfig::new(4)?, support::catalog::tag_registry()?).await?;
    run_fixture(fixture, async |item_fixture| {
        let works = (0..6)
            .map(|index| support::work(ACCOUNT, index))
            .collect::<TestResult<Vec<_>>>()?;
        let sweep = works.first().ok_or("no work")?.sweep();
        let account = works.first().ok_or("no work")?.scope().account().clone();
        let plan = inventory_engine::inventory::SweepPlan::new(
            inventory_engine::inventory::SweepSelection::from_dimensions(
                inventory_engine::inventory::SweepSelectionMode::Full,
                account.clone(),
                inventory_engine::inventory::SweepPartition::Aws,
                Vec::new(),
                &[],
            )?,
            *item_fixture.store.registry().digest(),
            works.iter().map(WorkSpec::scope),
        )?;
        item_fixture
            .store
            .create_sweep_manifest_with_plan(sweep, &account, &plan)
            .await?;
        item_fixture.store.seed_works(&works).await?;
        let mut leases = item_fixture.store.claim_batch(sweep, 100, 60_000, 6).await?.into_iter();
        let mut owner_page = page(leases.next().ok_or("no owner lease")?, 0)?;
        let owner = owner_page.page.observations.first().ok_or("missing owner")?.key().clone();
        owner_page.page.tags.push(TagObservation::new(
            owner.clone(), TagCoverage::Complete, vec![Tag::new("known", "retained")?],
        )?);
        let tag_scope = ScopeKey::new(owner.account.clone(), owner.region.clone(),
            ServiceId::parse("example")?, OperationId::parse("ListThings1")?, Some(owner.clone()))?;
        let mut tag_work = WorkSpec::new(sweep.clone(), tag_scope.clone(), None, Vec::new())?;
        tag_work.mark_scope_member(owner.id.clone());
        owner_page.page.children.push(tag_work);
        check_eq!(item_fixture.store.commit_page(owner_page.page).await?.stats.resources_inserted, 1);
        let tag_lease = item_fixture.store.claim(sweep, 102, 60_000).await?.ok_or("missing dedicated tag lease")?;
        check_eq!(tag_lease.scope(), &tag_scope);
        check_eq!(tag_lease.scope().parent(), Some(&owner));

        let make_empty = |lease, at| WorkCommit::Page(support::page(lease, at));
        let make_finish = |lease, at, detail: &str| WorkCommit::Finish(ScopeFinish {
            lease, outcome: ScopeOutcome::Inaccessible, observed_at_ms: at, detail: Some(detail.to_owned()), carry_forward: None,
        });
        let first = make_empty(leases.next().ok_or("missing first page")?, 110);
        let second = make_finish(leases.next().ok_or("missing first finish")?, 111, "before");
        let dedicated = make_finish(tag_lease, 112, "tag denied");
        let fourth = make_empty(leases.next().ok_or("missing second page")?, 113);
        let fifth = make_finish(leases.next().ok_or("missing second finish")?, 114, "after");
        let mut continuing = support::page(leases.next().ok_or("missing continuation")?, 115);
        continuation(&mut continuing, b"terminal-batch-continues");
        continuing.keep_ms = Some(90_000);

        sqlx::query(
            "CREATE TABLE inventory.writer_test_tag_barrier                 (position bigint GENERATED ALWAYS AS IDENTITY, event text NOT NULL)",
        ).execute(&item_fixture.pool).await?;
        sqlx::query(
            "CREATE FUNCTION inventory.writer_test_tag_order() RETURNS trigger LANGUAGE plpgsql             AS $$ BEGIN INSERT INTO inventory.writer_test_tag_barrier(event)                 SELECT 'queue:'||count(*)||':'||min(state) FROM changed_rows HAVING count(*)>0;                 RETURN NULL; END $$",
        ).execute(&item_fixture.pool).await?;
        sqlx::query(
            "CREATE TRIGGER writer_test_tag_order AFTER UPDATE ON inventory.work_queue                 REFERENCING NEW TABLE AS changed_rows FOR EACH STATEMENT                 EXECUTE FUNCTION inventory.writer_test_tag_order()",
        ).execute(&item_fixture.pool).await?;
        sqlx::query(
            "CREATE FUNCTION inventory.writer_test_tag_position() RETURNS trigger LANGUAGE plpgsql             AS $$ BEGIN                 IF (SELECT count(*) FROM inventory.scope_outcomes WHERE observed_at IN(110,111)) <> 2                     OR EXISTS(SELECT 1 FROM inventory.scope_outcomes WHERE observed_at IN(112,113,114)) THEN                     RAISE EXCEPTION 'dedicated tag write crossed a queue barrier';                 END IF;                 INSERT INTO inventory.writer_test_tag_barrier(event) VALUES('tags'); RETURN NEW;             END $$",
        ).execute(&item_fixture.pool).await?;
        sqlx::query(
            "CREATE TRIGGER writer_test_tag_position BEFORE UPDATE ON inventory.tag_observations                 FOR EACH ROW EXECUTE FUNCTION inventory.writer_test_tag_position()",
        ).execute(&item_fixture.pool).await?;

        let batch = vec![first, second, dedicated, fourth, fifth, WorkCommit::Page(continuing)];
        if reject {
            return reject_dedicated_tag_finish(item_fixture, batch).await;
        }
        let receipts = item_fixture.store.commit_work_batch(batch)
            .await.map_err(|failure| failure.into_parts().1)?;
        check_eq!(receipts.len(), 6);
        let trace: Vec<String> = sqlx::query_scalar(
            "SELECT event FROM inventory.writer_test_tag_barrier ORDER BY position",
        ).fetch_all(&item_fixture.pool).await?;
        check_eq!(trace, ["queue:2:2", "tags", "queue:1:2", "queue:2:2", "queue:1:1"]);
        let observation: (String, i64, Option<i64>, String, String) = sqlx::query_as(
            "SELECT coverage,observed_at,last_complete_at,dedicated_sweep,dedicated_coverage                 FROM inventory.tag_observations WHERE id=$1",
        ).bind(owner.id.as_str()).fetch_one(&item_fixture.pool).await?;
        check_eq!(observation, ("failed".into(), 112, Some(101), sweep.as_str().to_owned(), "failed".into()));
        let tags: Vec<(String, String)> = sqlx::query_as(
            "SELECT tag_key,tag_value FROM inventory.tags WHERE id=$1",
        ).bind(owner.id.as_str()).fetch_all(&item_fixture.pool).await?;
        check_eq!(tags, [("known".into(), "retained".into())]);
        check_eq!(item_fixture.counts().await?, (1, 1, 6, 1));
        Ok(())
    }).await
}

async fn reject_dedicated_tag_finish(fixture: &Fixture, batch: Vec<WorkCommit>) -> TestResult {
    sqlx::query(
        "CREATE FUNCTION inventory.writer_test_reject_tag_finish() RETURNS trigger LANGUAGE plpgsql         AS $$ BEGIN             IF OLD.coverage IS DISTINCT FROM 'complete'                 OR OLD.last_complete_at IS DISTINCT FROM 101                 OR NEW.coverage IS DISTINCT FROM 'failed'                 OR NEW.dedicated_coverage IS DISTINCT FROM 'failed'                 OR NEW.observed_at IS DISTINCT FROM 112                 OR NEW.last_complete_at IS DISTINCT FROM 101                 OR (SELECT array_agg(event ORDER BY position) FROM inventory.writer_test_tag_barrier)                     IS DISTINCT FROM ARRAY['queue:2:2','tags']                 OR (SELECT count(*) FROM inventory.scope_outcomes WHERE observed_at IN(110,111)) <> 2                 OR EXISTS (SELECT 1 FROM inventory.scope_outcomes WHERE observed_at BETWEEN 112 AND 115)             THEN RAISE EXCEPTION 'unexpected dedicated tag rollback witness';             END IF;             RAISE EXCEPTION USING MESSAGE='reject after dedicated tag write', ERRCODE='P0001';         END $$",
    )
    .execute(&fixture.pool)
    .await?;
    sqlx::query(
        "CREATE TRIGGER writer_test_reject_tag_finish AFTER UPDATE ON inventory.tag_observations         FOR EACH ROW EXECUTE FUNCTION inventory.writer_test_reject_tag_finish()",
    )
    .execute(&fixture.pool)
    .await?;

    let before = tag_barrier_state(&fixture.pool).await?;
    let failure = match fixture.store.commit_work_batch(batch).await {
        Ok(_) => return Err("injected dedicated tag failure did not reject batch".into()),
        Err(failure) => failure,
    };
    let (items, error) = failure.into_parts();
    check_eq!(items.len(), 6);
    let StoreError::Postgres(sqlx::Error::Database(database_error)) = error else {
        return Err("expected PostgreSQL failpoint result".into());
    };
    check_eq!(database_error.code().as_deref(), Some("P0001"));
    check_eq!(database_error.message(), "reject after dedicated tag write");

    let fresh = PgPool::connect(fixture.database.url()).await?;
    let after = tag_barrier_state(&fresh).await;
    fresh.close().await;
    check_eq!(after?, before);
    Ok(())
}

async fn tag_barrier_state(pool: &PgPool) -> TestResult<String> {
    Ok(sqlx::query_scalar(
        "SELECT jsonb_build_object(             'queue',(SELECT jsonb_agg(to_jsonb(t) ORDER BY sweep_id,scope_key) FROM inventory.work_queue t),             'outcomes',(SELECT jsonb_agg(to_jsonb(t) ORDER BY sweep_id,scope_key) FROM inventory.scope_outcomes t),             'tokens',(SELECT jsonb_agg(to_jsonb(t) ORDER BY sweep_id,scope_key,digest) FROM inventory.work_tokens t),             'tags',(SELECT jsonb_agg(to_jsonb(t) ORDER BY account,region,kind,id,tag_key) FROM inventory.tags t),             'coverage',(SELECT jsonb_agg(to_jsonb(t) ORDER BY account,region,kind,id) FROM inventory.tag_observations t),             'resources',(SELECT jsonb_agg(to_jsonb(t) ORDER BY account,region,kind,id) FROM inventory.resources t),             'scopes',(SELECT jsonb_agg(to_jsonb(t) ORDER BY account,region,kind,id,scope_key) FROM inventory.resource_scopes t),             'outbox',(SELECT jsonb_agg(to_jsonb(t) ORDER BY resource_key) FROM inventory.projection_outbox t),             'trace',(SELECT jsonb_agg(event ORDER BY position) FROM inventory.writer_test_tag_barrier)         )::text",
    )
    .fetch_one(pool)
    .await?)
}
