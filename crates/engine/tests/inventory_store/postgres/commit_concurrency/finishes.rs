use super::*;
use inventory_core::inventory::{Region, ScopeOutcome};
use inventory_engine::inventory::{
    BatchCommit, ChangeStats, ScopeFinish, StoreError, WorkCommit, WorkCommitResult, WorkLease,
};

fn terminal(lease: WorkLease, outcome: ScopeOutcome, at: i64) -> WorkCommit {
    WorkCommit::Finish(ScopeFinish {
        lease,
        outcome,
        observed_at_ms: at,
        detail: Some(outcome.as_str().to_owned()),
    })
}

fn successful(page: PageCommit) -> WorkCommit {
    WorkCommit::Page(BatchCommit {
        page,
        keep_ms: None,
    })
}

async fn seeded(store: &PgStore, sweep: &str, count: u16) -> TestResult<Vec<WorkLease>> {
    let id = SweepId::new(sweep.into())?;
    store.create_sweep_manifest(&id, A).await?;
    let works = (0..count)
        .map(|index| terminal::regional_work(sweep, &format!("us-east-{}", index + 1)))
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    Ok(store.claim_batch(&id, 100, 10_000, count).await?)
}

async fn counts(pool: &PgPool) -> TestResult<(i64, i64, i64)> {
    Ok(sqlx::query_as("SELECT (SELECT count(*) FROM inventory.resources),(SELECT count(*) FROM inventory.scope_outcomes),(SELECT count(*) FROM inventory.projection_outbox)").fetch_one(pool).await?)
}

fn stats(result: &WorkCommitResult) -> ChangeStats {
    match result {
        WorkCommitResult::Page { result, .. } => result.stats,
        WorkCommitResult::Finish(stats) => *stats,
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn mixed_page_and_stale_finish_validate_every_lease_before_any_effect() -> TestResult {
    run(async |store, pool, _| {
        let valid = successful(simple(store, "mixed-valid", A).await?);
        let stale = page(store, "mixed-stale", B, Vec::new(), &[], true).await?.lease;
        store.release_lease(stale.clone()).await?;
        sqlx::query("CREATE FUNCTION inventory.reject_early_resource() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'resource write preceded terminal fence'; END $$").execute(pool).await?;
        sqlx::query("CREATE TRIGGER reject_early_resource BEFORE INSERT ON inventory.resources FOR EACH ROW EXECUTE FUNCTION inventory.reject_early_resource()").execute(pool).await?;
        let batch = [valid, terminal(stale, ScopeOutcome::Inaccessible, 101)];
        assert!(matches!(store.commit_work_batch(&batch).await, Err(StoreError::StaleLease)));
        assert_eq!(counts(pool).await?, (0, 0, 0));
        sqlx::query("DROP TRIGGER reject_early_resource ON inventory.resources").execute(pool).await?;
        let result = store.commit_work_batch(std::slice::from_ref(batch.first().ok_or("valid input absent")?)).await?;
        assert_eq!(stats(result.first().ok_or("valid result absent")?).resources_inserted, 1);
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn page_and_finish_of_the_same_scope_are_rejected_without_consuming_work() -> TestResult {
    run(async |store, pool, _| {
        let page = simple(store, "duplicate-mixed", A).await?;
        let finish = terminal(page.lease.clone(), ScopeOutcome::Failed, 101);
        let batch = [successful(page), finish];
        assert!(matches!(store.commit_work_batch(&batch).await, Err(StoreError::Invalid("commit batch repeats a leased scope"))));
        assert_eq!(counts(pool).await?, (0, 0, 0));
        assert_eq!(store.commit_work_batch(std::slice::from_ref(batch.last().ok_or("finish absent")?)).await?.len(), 1);
        let row: (i64, String) = sqlx::query_as("SELECT w.state,o.outcome FROM inventory.work_queue w JOIN inventory.scope_outcomes o USING(sweep_id,scope_key)").fetch_one(pool).await?;
        assert_eq!(row, (2, "failed".into()));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn vector_finish_preserves_cursor_authority_and_exact_outcome_semantics() -> TestResult {
    run(async |store, pool, _| {
        let mut leases = seeded(store, "finish-fields", 4).await?.into_iter();
        let complete = leases.next().ok_or("complete absent")?;
        let denied = leases.next().ok_or("denied absent")?;
        let partial = leases.next().ok_or("partial absent")?;
        let empty_page = leases.next().ok_or("page absent")?;
        sqlx::query("UPDATE inventory.work_queue SET token=decode('010203','hex'),last_complete=17,authority_complete=0").execute(pool).await?;
        let before: Vec<(Vec<u8>, i64, i64, i64, Vec<u8>, Vec<u8>)> = sqlx::query_as("SELECT scope_key,generation,authority_generation,authority_complete,bindings,context FROM inventory.work_queue ORDER BY scope_key").fetch_all(pool).await?;
        let batch = [terminal(denied, ScopeOutcome::Inaccessible, 102), successful(support::page(empty_page, Vec::new(), true, None, 104)), terminal(complete, ScopeOutcome::Complete, 101), terminal(partial, ScopeOutcome::Partial, 103)];
        let results = store.commit_work_batch(&batch).await?;
        assert_eq!(results.len(), 4);
        for (input, result) in batch.iter().zip(&results) {
            assert!(matches!((input, result), (WorkCommit::Page(_), WorkCommitResult::Page { kept: None, .. }) | (WorkCommit::Finish(_), WorkCommitResult::Finish(_))));
            assert_eq!(stats(result), ChangeStats::default());
        }
        let after: Vec<(Vec<u8>, i64, i64, i64, Vec<u8>, Vec<u8>)> = sqlx::query_as("SELECT scope_key,generation,authority_generation,authority_complete,bindings,context FROM inventory.work_queue ORDER BY scope_key").fetch_all(pool).await?;
        assert_eq!(after, before);
        let rows: Vec<(i64, Option<Vec<u8>>, i64, i64, String, i64, Option<String>)> = sqlx::query_as("SELECT w.state,w.token,w.lease_until,w.last_complete,o.outcome,o.observed_at,o.detail FROM inventory.work_queue w JOIN inventory.scope_outcomes o USING(sweep_id,scope_key) ORDER BY w.scope_key").fetch_all(pool).await?;
        assert_eq!(rows, [
            (2, Some(vec![1,2,3]), 0, 101, "complete".into(), 101, Some("complete".into())),
            (2, Some(vec![1,2,3]), 0, 17, "inaccessible".into(), 102, Some("inaccessible".into())),
            (2, Some(vec![1,2,3]), 0, 17, "partial".into(), 103, Some("partial".into())),
            (2, None, 0, 17, "complete".into(), 104, None),
        ]);
        assert!(matches!(store.commit_work_batch(&batch).await, Err(StoreError::StaleLease)));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn denied_or_failed_finish_never_advances_a_prior_absence_miss() -> TestResult {
    run(async |store, pool, _| {
        let initial = page(store, "finish-protected", A, vec![observation(A, "protected", "value")?], &[], true).await?;
        store.commit_page(initial).await?;
        store.commit_page(page(store, "finish-first-miss", A, Vec::new(), &[], true).await?).await?;
        let before: (i64, String, i64) = sqlx::query_as("SELECT missing_complete,completed_sweep,last_seen FROM inventory.resource_scopes WHERE id='protected'").fetch_one(pool).await?;
        assert_eq!(before.0, 1);
        for (index, outcome) in [ScopeOutcome::Inaccessible, ScopeOutcome::Unsupported, ScopeOutcome::Failed, ScopeOutcome::Partial, ScopeOutcome::Unobserved].into_iter().enumerate() {
            let own = page(store, &format!("denied-protect-{index}"), A, Vec::new(), &[], true).await?.lease;
            let companion = page(store, &format!("denied-companion-{index}"), B, Vec::new(), &[], true).await?;
            let results = store.commit_work_batch(&[terminal(own, outcome, 101), successful(companion)]).await?;
            assert!(results.iter().all(|result| stats(result).resources_deleted == 0));
            let after: (i64, String, i64) = sqlx::query_as("SELECT missing_complete,completed_sweep,last_seen FROM inventory.resource_scopes WHERE id='protected'").fetch_one(pool).await?;
            assert_eq!(after, before);
        }
        let base = work("finish-unknown-prefix", A, &[])?;
        store.create_sweep_manifest(base.sweep(), A).await?;
        let unknown = WorkSpec::new(base.sweep().clone(), base.scope().clone(), Some(b"unknown-prefix".to_vec()), Vec::new())?;
        store.seed_works(&[unknown]).await?;
        let tail = claim(store, "finish-unknown-prefix", 100).await?;
        assert!(tail.token().is_some());
        let companion = page(store, "finish-prefix-other", B, Vec::new(), &[], true).await?;
        let results = store.commit_work_batch(&[terminal(tail, ScopeOutcome::Complete, 101), successful(companion)]).await?;
        assert!(results.iter().all(|result| stats(result).resources_deleted == 0));
        let after: (i64, String, i64) = sqlx::query_as("SELECT missing_complete,completed_sweep,last_seen FROM inventory.resource_scopes WHERE id='protected'").fetch_one(pool).await?;
        assert_eq!(after, before);
        let own = page(store, "finish-authoritative", A, Vec::new(), &[], true).await?.lease;
        let companion = page(store, "finish-authoritative-other", B, Vec::new(), &[], true).await?;
        let result = store.commit_work_batch(&[successful(companion), terminal(own, ScopeOutcome::Complete, 102)]).await?;
        assert_eq!(stats(result.last().ok_or("last result absent")?).resources_deleted, 1);
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn mixed_child_admission_keeps_queue_open_until_the_child_really_finishes() -> TestResult {
    run(async |store, pool, _| {
        let [one, two]: [WorkLease; 2] = seeded(store, "mixed-child", 2)
            .await?
            .try_into()
            .map_err(|_| "pair absent")?;
        let mut parent = support::page(one, Vec::new(), true, None, 101);
        parent
            .children
            .push(terminal::regional_work("mixed-child", "us-west-2")?);
        let results = store
            .commit_work_batch(&[successful(parent), terminal(two, ScopeOutcome::Failed, 102)])
            .await?;
        assert_eq!(results.len(), 2);
        let completed: i64 = sqlx::query_scalar(
            "SELECT completed FROM inventory.sweeps WHERE sweep_id='mixed-child'",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(completed, 0);
        let pending = claim(store, "mixed-child", 103).await?;
        assert_eq!(pending.scope().region(), &Region::parse("us-west-2")?);
        store
            .finish_scope(pending, ScopeOutcome::Unsupported, 104, None)
            .await?;
        let summary = store
            .sweep_summary(&SweepId::new("mixed-child".into())?)
            .await?;
        assert_eq!(summary.work_pending, 0);
        let completed: i64 = sqlx::query_scalar(
            "SELECT completed FROM inventory.sweeps WHERE sweep_id='mixed-child'",
        )
        .fetch_one(pool)
        .await?;
        // Queue drainage is independent of the successful-sweep marker: a
        // failed or unsupported listing must not claim complete coverage.
        assert_eq!(completed, 0);
        let outcomes: Vec<String> = sqlx::query_scalar(
            "SELECT outcome FROM inventory.scope_outcomes WHERE sweep_id='mixed-child' ORDER BY outcome",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(outcomes, ["complete", "failed", "unsupported"]);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn mixed_finish_row_wait_rechecks_the_exact_deadline_before_any_outcome() -> TestResult {
    run(async |store, pool, _| {
        let [one, two, _pending]: [WorkLease; 3] = seeded(store, "mixed-wait", 3).await?.try_into().map_err(|_| "triple absent")?;
        let batch = [successful(support::page(two, Vec::new(), true, None, 101)), terminal(one, ScopeOutcome::Failed, 101)];
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        sqlx::query("UPDATE inventory.work_queue SET lease_until=lease_until+1 WHERE sweep_id='mixed-wait' AND scope_key=(SELECT scope_key FROM inventory.work_queue WHERE sweep_id='mixed-wait' ORDER BY scope_key LIMIT 1)").execute(&mut *guard).await?;
        let driver = async {
            let blocked = wait_blocked(pool, blocker, 1).await;
            if blocked.is_ok() {
                let mut observer = pool.begin().await?;
                let unlocked = sqlx::query("SELECT generation FROM inventory.work_queue WHERE sweep_id='mixed-wait' AND scope_key=(SELECT scope_key FROM inventory.work_queue WHERE sweep_id='mixed-wait' ORDER BY scope_key LIMIT 1 OFFSET 1) FOR UPDATE NOWAIT").fetch_one(&mut *observer).await;
                observer.rollback().await?;
                unlocked?;
            }
            guard.commit().await?;
            blocked?;
            Ok::<_, Box<dyn std::error::Error>>(())
        };
        let (result, observed) = tokio::join!(store.commit_work_batch(&batch), driver);
        observed?;
        assert!(matches!(result, Err(StoreError::StaleLease)));
        assert_eq!(counts(pool).await?, (0, 0, 0));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancelling_mixed_bulk_outcomes_rolls_back_and_keeps_exact_retry_leases() -> TestResult {
    run(async |store, pool, _| {
        let [one, two, _pending]: [WorkLease; 3] = seeded(store, "mixed-cancel", 3).await?.try_into().map_err(|_| "triple absent")?;
        let batch = [terminal(one, ScopeOutcome::Unsupported, 101), successful(support::page(two, Vec::new(), true, None, 101))];
        sqlx::query("CREATE FUNCTION inventory.pause_mixed_outcome() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(77,702); RETURN NEW; END $$").execute(pool).await?;
        sqlx::query("CREATE TRIGGER pause_mixed_outcome BEFORE INSERT ON inventory.scope_outcomes FOR EACH ROW EXECUTE FUNCTION inventory.pause_mixed_outcome()").execute(pool).await?;
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(77,702)").execute(&mut *guard).await?;
        let mut writing = Box::pin(store.commit_work_batch(&batch));
        let observed = tokio::select! {
            result = &mut writing => { result?; Err("mixed outcome escaped lock".into()) },
            blocked = wait_blocked(pool, blocker, 1) => blocked.map(|_| ()),
        };
        drop(writing);
        guard.rollback().await?;
        observed?;
        assert_eq!(store.commit_work_batch(&batch).await?.len(), 2);
        assert_eq!(counts(pool).await?, (0, 2, 0));
        assert!(matches!(store.commit_work_batch(&batch).await, Err(StoreError::StaleLease)));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn forged_complete_stage_rejects_every_input_before_page_or_outcome_effects() -> TestResult {
    run(async |store, pool, _| {
        let good = simple(store, "good-stage", A).await?;
        let base = work("forged-complete", B, &[])?;
        let forged = WorkSpec::new(
            base.sweep().clone(),
            base.scope().clone().with_branch("UNREVIEWED".into())?,
            None,
            Vec::new(),
        )?;
        store.create_sweep_manifest(forged.sweep(), B).await?;
        store.seed_works(&[forged]).await?;
        let lease = claim(store, "forged-complete", 100).await?;
        let batch = [
            successful(good),
            terminal(lease.clone(), ScopeOutcome::Complete, 101),
        ];
        assert!(matches!(
            store.commit_work_batch(&batch).await,
            Err(StoreError::Invalid(_))
        ));
        assert_eq!(counts(pool).await?, (0, 0, 0));
        let result = store
            .commit_work_batch(&[terminal(lease, ScopeOutcome::Inaccessible, 101)])
            .await?;
        assert!(matches!(result.first(), Some(WorkCommitResult::Finish(_))));
        Ok(())
    })
    .await
}

async fn paired(store: &PgStore, sweep: &str, account: &str) -> TestResult<[WorkLease; 2]> {
    let id = SweepId::new(sweep.into())?;
    store.create_sweep_manifest(&id, account).await?;
    let works = ["us-east-1", "us-west-2"]
        .into_iter()
        .map(|region| {
            let base = work(sweep, account, &[])?;
            Ok(WorkSpec::new(
                id.clone(),
                ScopeKey::new(
                    AccountId::parse(account)?,
                    Region::parse(region)?,
                    base.scope().service().clone(),
                    base.scope().operation().clone(),
                    None,
                )?,
                None,
                Vec::new(),
            )?)
        })
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    store
        .claim_batch(&id, 100, 10_000, 2)
        .await?
        .try_into()
        .map_err(|_| "pair absent".into())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn mixed_sweeps_attribute_deletions_to_last_input_even_when_it_is_a_failed_finish()
-> TestResult {
    run(async |store, pool, _| {
        for (account, prefix, ids) in [(A, "a", vec!["a"]), (B, "b", vec!["b1", "b2"])] {
            let observations = ids.into_iter().map(|id| observation(account, id, id)).collect::<TestResult<Vec<_>>>()?;
            store.commit_page(page(store, &format!("mixed-initial-{prefix}"), account, observations, &[], true).await?).await?;
            store.commit_page(page(store, &format!("mixed-miss-{prefix}"), account, Vec::new(), &[], true).await?).await?;
        }
        let [a_east, a_west] = paired(store, "mixed-last-a", A).await?;
        let [b_east, b_west] = paired(store, "mixed-last-b", B).await?;
        let batch = [successful(support::page(a_east, Vec::new(), true, None, 103)), terminal(b_east, ScopeOutcome::Complete, 104), terminal(a_west, ScopeOutcome::Failed, 105), successful(support::page(b_west, Vec::new(), true, None, 106))];
        let results = store.commit_work_batch(&batch).await?;
        assert_eq!(results.iter().map(|result| stats(result).resources_deleted).collect::<Vec<_>>(), [0, 0, 1, 2]);
        assert!(matches!(results.get(2), Some(WorkCommitResult::Finish(_))));
        let ended: Vec<(String, i64, i64)> = sqlx::query_as("SELECT sweep_id,completed,ended_at FROM inventory.sweeps WHERE sweep_id IN('mixed-last-a','mixed-last-b') ORDER BY sweep_id").fetch_all(pool).await?;
        assert_eq!(ended, [("mixed-last-a".into(), 0, 0), ("mixed-last-b".into(), 1, 106)]);
        let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue WHERE sweep_id IN('mixed-last-a','mixed-last-b') AND state<>2").fetch_one(pool).await?;
        assert_eq!(pending, 0);
        assert_eq!(counts(pool).await?.0, 0);
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn final_drain_failure_rolls_back_mixed_finish_page_and_projection_effects() -> TestResult {
    run(async |store, pool, _| {
        let resource_page = page(store, "finish-drain-page", A, vec![observation(A, "new", "value")?], &[], true).await?;
        let finish = page(store, "finish-drain-error", B, Vec::new(), &[], true).await?.lease;
        let batch = [successful(resource_page), terminal(finish, ScopeOutcome::Inaccessible, 101)];
        sqlx::query("CREATE FUNCTION inventory.reject_mixed_drain() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'mixed final drain failure'; END $$").execute(pool).await?;
        sqlx::query("CREATE TRIGGER reject_mixed_drain BEFORE UPDATE ON inventory.sweeps FOR EACH ROW EXECUTE FUNCTION inventory.reject_mixed_drain()").execute(pool).await?;
        assert!(matches!(store.commit_work_batch(&batch).await, Err(StoreError::Sqlite(_))));
        assert_eq!(counts(pool).await?, (0, 0, 0));
        let active: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue WHERE state=1 AND lease_until>0").fetch_one(pool).await?;
        assert_eq!(active, 2);
        sqlx::query("DROP TRIGGER reject_mixed_drain ON inventory.sweeps").execute(pool).await?;
        let results = store.commit_work_batch(&batch).await?;
        assert_eq!(results.len(), 2);
        assert_eq!(stats(results.first().ok_or("page result absent")?).resources_inserted, 1);
        assert_eq!(counts(pool).await?, (1, 2, 1));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn mixed_kept_page_and_terminal_finish_return_independent_typed_results() -> TestResult {
    run(async |store, pool, _| {
        let continued = simple(store, "finish-keep-page", A).await?;
        let finish = page(store, "finish-keep-error", B, Vec::new(), &[], true)
            .await?
            .lease;
        let batch = [
            terminal(finish, ScopeOutcome::Failed, 101),
            WorkCommit::Page(BatchCommit {
                page: continued,
                keep_ms: Some(20_000),
            }),
        ];
        let mut results = store.commit_work_batch(&batch).await?.into_iter();
        assert!(matches!(results.next(), Some(WorkCommitResult::Finish(_))));
        let Some(WorkCommitResult::Page {
            result,
            kept: Some(lease),
        }) = results.next()
        else {
            return Err("kept page result absent".into());
        };
        assert_eq!(result.stats.resources_inserted, 1);
        assert_eq!(result.next_generation, Some(lease.generation()));
        assert_eq!(lease.token(), Some(b"next-page".as_slice()));
        store
            .commit_page(support::page(*lease, Vec::new(), true, None, 102))
            .await?;
        let states: Vec<i64> =
            sqlx::query_scalar("SELECT state FROM inventory.work_queue ORDER BY sweep_id")
                .fetch_all(pool)
                .await?;
        assert_eq!(states, [2, 2]);
        Ok(())
    })
    .await
}
