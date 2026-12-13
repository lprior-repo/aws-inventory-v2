#[path = "staging/property.rs"]
mod property;

use super::*;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn reference_stages_are_reused_across_pages_in_one_transaction() -> TestResult {
    run_single_connection(async |store, pool, _| {
        let source_a = source_page(store, "stage-source-a", "source-a", "target-a").await?;
        let target_a = target_page(store, "stage-target-a", "target-a").await?;
        let results = store.commit_pages(vec![source_a, target_a]).await?;
        assert_eq!(
            results
                .iter()
                .map(|result| result.stats.edges_changed)
                .collect::<Vec<_>>(),
            [0, 1]
        );
        assert_eq!(
            edge_rows(pool).await?,
            [("source-a".into(), B.into(), "target-a".into()),]
        );
        let resolutions: Vec<(String, String)> = sqlx::query_as(
            "SELECT from_id,resolution FROM inventory.unresolved_refs ORDER BY from_id",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(resolutions, [("source-a".into(), "resolved".into()),]);
        assert_eq!(
            projection_keys(store).await?,
            BTreeSet::from([key(A, "source-a")?, key(B, "target-a")?,])
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn reference_stage_rollback_can_be_retried_without_stale_rows_or_endpoints() -> TestResult {
    run_single_connection(async |store, pool, _| {
        let source = source_page(store, "stage-rollback-source", "source", "target-old").await?;
        let target = target_page(store, "stage-rollback-target-old", "target-old").await?;
        let committed = store.commit_pages(vec![source, target]).await?;
        assert_eq!(committed[1].stats.edges_changed, 1);
        let before = store.drain_projection(16).await?;

        let update = source_page(store, "stage-retry-source", "source", "target-new").await?;
        let retry_lease = update.lease.clone();
        sqlx::query(
            "ALTER TABLE inventory.work_queue ADD CONSTRAINT reject_reference_retry CHECK(sweep_id <> 'stage-retry-source' OR state <> 2)",
        )
        .execute(pool)
        .await?;
        assert!(matches!(
            store.commit_page(update).await,
            Err(inventory_engine::inventory::StoreError::Postgres(sqlx::Error::Database(error)))
                if error.constraint() == Some("reject_reference_retry")
        ));
        assert_eq!(store.drain_projection(16).await?, before);
        assert_eq!(
            edge_rows(pool).await?,
            [("source".into(), B.into(), "target-old".into())]
        );
        let rejected: (String, String) = sqlx::query_as(
            "SELECT target_value,resolution FROM inventory.unresolved_refs WHERE from_id='source'",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(rejected, (named_arn(B, "target-old"), "resolved".into()));
        sqlx::query("ALTER TABLE inventory.work_queue DROP CONSTRAINT reject_reference_retry")
            .execute(pool)
            .await?;

        let source_result = store
            .commit_page(source_page_on_lease(retry_lease, "source", "target-new")?)
            .await?;
        assert_eq!(source_result.stats.edges_changed, 0);
        let target_result = store
            .commit_page(target_page(store, "stage-retry-target", "target-new").await?)
            .await?;
        assert_eq!(target_result.stats.edges_changed, 1);
        assert_eq!(
            edge_rows(pool).await?,
            [("source".into(), B.into(), "target-new".into())]
        );
        let resolved: (String, String) = sqlx::query_as(
            "SELECT target_value,resolution FROM inventory.unresolved_refs WHERE from_id='source'",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(resolved, (named_arn(B, "target-new"), "resolved".into()));
        assert_eq!(
            projection_keys(store).await?,
            BTreeSet::from([key(A, "source")?, key(B, "target-old")?, key(B, "target-new")?])
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn repeated_reference_commits_on_one_connection_replace_only_their_own_edges() -> TestResult {
    run_single_connection(async |store, pool, _| {
        for (source_id, target_id, suffix) in
            [("source-a", "target-a", "a"), ("source-b", "target-b", "b")]
        {
            let source = source_page(
                store,
                &format!("repeat-source-{suffix}"),
                source_id,
                target_id,
            )
            .await?;
            let first = store.commit_page(source).await?;
            assert_eq!(first.stats.edges_changed, 0);
            let target = target_page(store, &format!("repeat-target-{suffix}"), target_id).await?;
            let second = store.commit_page(target).await?;
            assert_eq!(second.stats.edges_changed, 1);
            let expected_edges = if source_id == "source-a" {
                vec![("source-a".into(), B.into(), "target-a".into())]
            } else {
                vec![
                    ("source-a".into(), B.into(), "target-a".into()),
                    ("source-b".into(), B.into(), "target-b".into()),
                ]
            };
            assert_eq!(edge_rows(pool).await?, expected_edges);
            assert_eq!(
                projection_keys(store).await?,
                BTreeSet::from([key(A, source_id)?, key(B, target_id)?])
            );
            // Consume the current outbox rows before the next transaction so
            // each assertion checks only that commit pair's endpoints.
            let pending = store.drain_projection(16).await?;
            let acknowledgements = pending
                .into_iter()
                .map(|row| {
                    Ok(inventory_engine::inventory::ProjectionAck::new(
                        row.key.ok_or("projection endpoint is absent")?,
                        row.revision,
                    )?)
                })
                .collect::<TestResult<Vec<_>>>()?;
            store.ack_projection_batch(&acknowledgements).await?;
        }
        Ok(())
    })
    .await
}

async fn run_single_connection(
    check: impl AsyncFn(&PgStore, &PgPool, &str) -> TestResult,
) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let pool = PgPool::connect(database.url()).await?;
    let store = PgStore::create(&url, reference_registry()?, PgWriteConfig::new(1)?).await?;
    let result = check(&store, &pool, database.url()).await;
    store.close().await;
    pool.close().await;
    database.finish().await?;
    result
}

async fn source_page(
    store: &PgStore,
    sweep: &str,
    source_id: &str,
    target_id: &str,
) -> TestResult<PageCommit> {
    let target_value = named_arn(B, target_id);
    let page = page(
        store,
        sweep,
        A,
        vec![observation(A, source_id, &target_value)?],
        &[&target_value],
        true,
    )
    .await?;
    source_page_on_lease(page.lease, source_id, target_id)
}

fn source_page_on_lease(
    lease: inventory_engine::inventory::WorkLease,
    source_id: &str,
    target_id: &str,
) -> TestResult<PageCommit> {
    let target_value = named_arn(B, target_id);
    let mut unresolved = reference(A, B, "references")?;
    unresolved.from = key(A, source_id)?;
    unresolved.target = ReferenceTarget::new(
        AccountId::parse(B)?,
        Region::parse("us-east-1")?,
        Kind::parse("AWS::Example::Kind0")?,
        vec![FieldId::new(4)?],
        ResourceId::parse(&target_value)?,
    )?;
    Ok(PageCommit {
        lease,
        observations: vec![observation(A, source_id, &target_value)?],
        edges: Vec::new(),
        unresolved: vec![unresolved],
        tags: Vec::new(),
        next_token: None,
        continuation_digest: None,
        children: Vec::new(),
        done: true,
        observed_at_ms: 101,
    })
}

async fn target_page(store: &PgStore, sweep: &str, target_id: &str) -> TestResult<PageCommit> {
    let target_value = named_arn(B, target_id);
    page(
        store,
        sweep,
        B,
        vec![observation(B, target_id, &target_value)?],
        &[],
        true,
    )
    .await
}

fn named_arn(account: &str, id: &str) -> String {
    format!("arn:aws:example:us-east-1:{account}:thing/{id}")
}

async fn edge_rows(pool: &PgPool) -> TestResult<Vec<(String, String, String)>> {
    Ok(sqlx::query_as(
        "SELECT from_id,to_account,to_id FROM inventory.edges WHERE from_account=$1 ORDER BY from_id,to_account,to_id",
    )
    .bind(A)
    .fetch_all(pool)
    .await?)
}

async fn projection_keys(store: &PgStore) -> TestResult<BTreeSet<ResourceKey>> {
    let mut keys = BTreeSet::new();
    for row in store.drain_projection(1026).await? {
        if row.full_rebuild {
            return Err("unexpected full projection rebuild".into());
        }
        keys.insert(row.key.ok_or("projection endpoint is absent")?);
    }
    Ok(keys)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn late_target_republishes_every_source_across_reference_and_endpoint_pages() -> TestResult {
    run_single_connection(async |store, pool, _| {
        // Four full reference batches and a partial second endpoint batch.
        let mut source = page(store, "many-sources", A, Vec::new(), &[&arn(B)], true).await?;
        let mut expected = BTreeSet::new();
        for index in 0..1024 {
            let id = format!("source-{index:04}");
            source.observations.push(observation(A, &id, "source")?);
            let mut link = reference(A, B, "references")?;
            link.from = key(A, &id)?;
            expected.insert(link.from.clone());
            source.unresolved.push(link);
        }
        assert_eq!(store.commit_page(source).await?.stats.edges_changed, 0);
        let pending = store.drain_projection(1025).await?;
        assert_eq!(pending.len(), 1024);
        for batch in pending.chunks(1000) {
            let acks = batch
                .iter()
                .map(|row| {
                    Ok(inventory_engine::inventory::ProjectionAck::new(
                        row.key.clone().ok_or("missing source key")?,
                        row.revision,
                    )?)
                })
                .collect::<TestResult<Vec<_>>>()?;
            store.ack_projection_batch(&acks).await?;
        }
        assert!(store.drain_projection(1).await?.is_empty());
        let target = target_page(store, "late-target", "target").await?;
        assert_eq!(store.commit_page(target).await?.stats.edges_changed, 1024);
        let resolved: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM inventory.unresolved_refs WHERE resolution='resolved'",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(resolved, 1024);
        assert_eq!(edge_rows(pool).await?.len(), 1024);
        expected.insert(key(B, "target")?);
        assert_eq!(projection_keys(store).await?, expected);
        Ok(())
    })
    .await
}
