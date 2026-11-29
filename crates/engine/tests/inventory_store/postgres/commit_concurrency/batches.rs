use super::*;
use inventory_engine::inventory::{BatchCommit, BatchCounts, InventoryStore, StoreError};
use std::num::NonZeroUsize;

async fn item(store: &PgStore, sweep: &str, account: &str, done: bool) -> TestResult<BatchCommit> {
    Ok(BatchCommit {
        page: page(
            store,
            sweep,
            account,
            vec![observation(account, "item", sweep)?],
            &[],
            done,
        )
        .await?,
        keep_ms: None,
    })
}

async fn counts(pool: &PgPool) -> TestResult<(i64, i64, i64, i64, i64)> {
    Ok(sqlx::query_as("SELECT (SELECT count(*) FROM inventory.resources),\
        (SELECT count(*) FROM inventory.resource_facets),(SELECT count(*) FROM inventory.resource_scopes),\
        (SELECT count(*) FROM inventory.work_tokens),(SELECT count(*) FROM inventory.projection_outbox)")
        .fetch_one(pool).await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn mixed_batch_keeps_releases_and_finishes_leases_in_input_order() -> TestResult {
    run(async |store, pool, _| {
        let released = item(store, "mixed-released", A, false).await?;
        let mut kept = item(store, "mixed-kept", B, false).await?;
        kept.keep_ms = Some(20_000);
        let terminal = item(store, "mixed-terminal", C, true).await?;
        let batch = [kept, terminal, released];
        let results = store.commit_batch(&batch).await?;
        assert_eq!(results.len(), 3);
        for ((result, kept), input) in results.iter().zip(&batch) {
            assert_eq!(result.stats.resources_inserted, 1);
            assert_eq!(result.next_generation.is_none(), input.page.done);
            assert_eq!(kept.is_some(), input.keep_ms.is_some());
            if let Some(kept) = kept {
                assert_eq!(kept.sweep(), input.page.lease.sweep());
                assert_eq!(kept.token(), input.page.next_token.as_deref());
            }
        }
        let rows: Vec<(String, i64)> =
            sqlx::query_as("SELECT sweep_id,state FROM inventory.work_queue ORDER BY sweep_id")
                .fetch_all(pool)
                .await?;
        assert_eq!(
            rows,
            [
                ("mixed-kept".into(), 1),
                ("mixed-released".into(), 0),
                ("mixed-terminal".into(), 2)
            ]
        );
        assert_eq!(counts(pool).await?, (3, 3, 3, 2, 3));
        let finished = results
            .into_iter()
            .find_map(|(_, kept)| kept)
            .ok_or("kept result absent")?;
        store
            .commit_page(support::page(finished, Vec::new(), true, None, 102))
            .await?;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn stale_member_rejects_the_whole_batch_and_valid_input_can_be_isolated() -> TestResult {
    run(async |store, pool, _| {
        let valid = item(store, "valid-member", A, false).await?;
        let stale = item(store, "stale-member", B, false).await?;
        store.release_lease(stale.page.lease.clone()).await?;
        let batch = [valid, stale];
        assert!(matches!(
            store.commit_batch(&batch).await,
            Err(StoreError::StaleLease)
        ));
        assert_eq!(counts(pool).await?, (0, 0, 0, 0, 0));
        let valid = batch.first().ok_or("first batch member absent")?;
        assert_eq!(
            store.commit_batch(std::slice::from_ref(valid)).await?.len(),
            1
        );
        assert_eq!(counts(pool).await?, (1, 1, 1, 1, 1));
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn all_lease_rows_are_validated_before_any_resource_row_is_written() -> TestResult {
    run(async |store, pool, _| {
        let valid = item(store, "prevalidate-a", A, false).await?;
        let stale = item(store, "prevalidate-z", B, false).await?;
        store.release_lease(stale.page.lease.clone()).await?;
        sqlx::query("CREATE FUNCTION inventory.reject_resource_write() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'resource write preceded lease validation'; END $$")
            .execute(pool).await?;
        sqlx::query("CREATE TRIGGER reject_resource_write BEFORE INSERT ON inventory.resources FOR EACH ROW EXECUTE FUNCTION inventory.reject_resource_write()")
            .execute(pool).await?;
        assert!(matches!(store.commit_batch(&[valid, stale]).await, Err(StoreError::StaleLease)));
        assert_eq!(counts(pool).await?, (0, 0, 0, 0, 0));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn late_failure_in_second_page_rolls_back_first_page_and_all_publication() -> TestResult {
    run(async |store, pool, _| {
        let first = item(store, "rollback-a", A, false).await?;
        let mut second = item(store, "rollback-b", B, false).await?;
        second.keep_ms = Some(i64::MAX);
        let batch = [first, second];
        assert!(matches!(
            store.commit_batch(&batch).await,
            Err(StoreError::Invalid("lease interval overflow"))
        ));
        assert_eq!(counts(pool).await?, (0, 0, 0, 0, 0));
        let state: Vec<(i64, bool)> = sqlx::query_as(
            "SELECT state,token IS NULL FROM inventory.work_queue ORDER BY sweep_id",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(state, [(1, true), (1, true)]);
        store
            .commit_batch(std::slice::from_ref(
                batch.first().ok_or("first input absent")?,
            ))
            .await?;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn duplicate_scope_is_rejected_without_consuming_its_lease() -> TestResult {
    run(async |store, pool, _| {
        let first = item(store, "duplicate-page", A, false).await?;
        let duplicate = BatchCommit {
            page: support::page(
                first.page.lease.clone(),
                vec![observation(A, "other", "other")?],
                false,
                Some(b"other".to_vec()),
                101,
            ),
            keep_ms: None,
        };
        let batch = [first, duplicate];
        assert!(matches!(
            store.commit_batch(&batch).await,
            Err(StoreError::Invalid("commit batch repeats a leased scope"))
        ));
        assert_eq!(counts(pool).await?, (0, 0, 0, 0, 0));
        store
            .commit_batch(std::slice::from_ref(
                batch.first().ok_or("first input absent")?,
            ))
            .await?;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancellation_at_one_batch_publication_rolls_back_every_page() -> TestResult {
    run(async |store, pool, _| {
        let batch = [
            item(store, "cancel-batch-a", A, false).await?,
            item(store, "cancel-batch-b", B, false).await?,
        ];
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(14,1)")
            .execute(&mut *guard)
            .await?;
        let mut committing = Box::pin(store.commit_batch(&batch));
        let observed = tokio::select! {
            result = &mut committing => {
                result?;
                Err("batch escaped the held publication fence".into())
            },
            blocked = wait_blocked(pool, blocker, 1) => blocked.map(|_| ()),
        };
        drop(committing);
        guard.rollback().await?;
        observed?;
        assert_eq!(counts(pool).await?, (0, 0, 0, 0, 0));
        assert_eq!(store.commit_batch(&batch).await?.len(), 2);
        assert_eq!(counts(pool).await?, (2, 2, 2, 2, 2));
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn multiple_copy_pages_consume_each_stage_before_the_next_page() -> TestResult {
    run(async |store, pool, url| {
        let first = item(store, "copy-batch-a", A, false).await?;
        let second = item(store, "copy-batch-b", B, false).await?;
        sqlx::query("CREATE TABLE inventory.stage_counts(remaining bigint NOT NULL)").execute(pool).await?;
        sqlx::query("CREATE FUNCTION inventory.stage_remaining() RETURNS trigger LANGUAGE plpgsql AS $$ DECLARE n bigint; BEGIN SELECT count(*) INTO n FROM pg_temp.stg_resources; INSERT INTO inventory.stage_counts VALUES(n); RETURN NULL; END $$")
            .execute(pool).await?;
        sqlx::query("CREATE TRIGGER stage_remaining AFTER INSERT ON inventory.resources FOR EACH STATEMENT EXECUTE FUNCTION inventory.stage_remaining()")
            .execute(pool).await?;
        let peer = PgStore::open(url, PgWriteConfig::new(1)?.with_copy_min_rows(NonZeroUsize::new(1).ok_or("COPY threshold absent")?)).await?;
        let result = peer.commit_batch(&[first, second]).await;
        peer.close().await;
        assert_eq!(result?.len(), 2);
        let remaining: Vec<i64> = sqlx::query_scalar("SELECT remaining FROM inventory.stage_counts").fetch_all(pool).await?;
        assert_eq!(remaining, [0, 0]);
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT account,f_1 FROM inventory.thing_table ORDER BY account").fetch_all(pool).await?;
        assert_eq!(rows, [(A.into(), "copy-batch-a".into()), (B.into(), "copy-batch-b".into())]);
        assert_eq!(counts(pool).await?, (2, 2, 2, 2, 2));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn batch_counts_match_payload_reservations_and_reject_page_257_without_mutation() -> TestResult
{
    run(async |store, _, _| {
        let input = item(store, "admission-count", A, false).await?;
        let bytes = input.payload_bytes()?;
        let mut counts = BatchCounts::default();
        for _ in 0..256 {
            counts.try_add(&input)?;
        }
        assert_eq!(counts.pages(), 256);
        assert_eq!(
            counts.payload_bytes(),
            bytes.checked_mul(256).ok_or("payload count overflow")?
        );
        let before = counts;
        assert!(matches!(
            counts.try_add(&input),
            Err(StoreError::Invalid(_))
        ));
        assert_eq!(counts, before);
        assert!(store.commit_batch(&[]).await?.is_empty());
        assert!(store.commit_pages(Vec::new()).await?.is_empty());
        assert!(
            store
                .commit_pages_keeping(Vec::new(), 1000)
                .await?
                .is_empty()
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cross_account_source_and_target_in_one_batch_publish_only_the_final_consistent_graph()
-> TestResult {
    run_with(cross_registry()?, async |store, pool, _| {
        let target_arn = arn(B);
        let mut source = page(
            store,
            "batch-source",
            A,
            vec![observation(A, "source", "source")?],
            &[&target_arn],
            false,
        )
        .await?;
        source.unresolved.push(reference(A, B, "references")?);
        let target = page(
            store,
            "batch-target",
            B,
            vec![observation(B, "target", &target_arn)?],
            &[],
            false,
        )
        .await?;
        let results = store.commit_pages(vec![source, target]).await?;
        assert_eq!(results.len(), 2);
        assert_eq!(endpoints(pool).await?, [(B.into(), "target".into())]);
        let projection = store.drain_projection(100).await?;
        assert_eq!(projection.len(), 2);
        assert!(
            projection
                .iter()
                .all(|entry| !entry.deleted && !entry.full_rebuild)
        );
        Ok(())
    })
    .await
}
