use super::*;

type Provenance = (
    String,
    String,
    Option<i64>,
    i64,
    String,
    String,
    Option<i64>,
);

async fn commit_inline_page(
    store: &PgStore,
    resource: &ResourceKey,
    sweep: &str,
    page_at: i64,
    tag_at: i64,
    value: &str,
) -> TestResult<()> {
    let file = snapshot_file_for_scope(
        resource,
        TagSource::Inline,
        page_at,
        sweep,
        &[("team", value)],
        "example",
        "ListThings0",
    )?;
    let snapshot = read_snapshot(&file)?;
    let lease = seed_and_claim_page_scope(store, resource, sweep, page_at).await?;
    let observation = tag_observation(
        resource.clone(),
        TagSource::Inline,
        TagCoverage::Complete,
        &[("team", value)],
    )?
    .with_observed_at_ms(tag_at)?;
    let page = page_commit_from_lease(lease, resource.clone(), page_at, vec![observation])?;
    snapshot.reconciled_page_commit(page, &[])?.commit(store).await?;
    Ok(())
}

async fn commit_failed_inline_page(
    store: &PgStore,
    resource: &ResourceKey,
    sweep: &str,
    page_at: i64,
    tag_at: i64,
) -> TestResult<()> {
    let detail = history(
        resource,
        TagCoverage::Failed,
        TagSource::Inline,
        tag_at,
        Some(tag_at),
        &[],
    )?;
    let file = snapshot_file_from_histories_for_scope(
        std::slice::from_ref(&detail),
        sweep,
        "example",
        "ListThings0",
    )?;
    let snapshot = read_snapshot(&file)?;
    let lease = seed_and_claim_page_scope(store, resource, sweep, page_at).await?;
    let observation = tag_observation(
        resource.clone(),
        TagSource::Inline,
        TagCoverage::Failed,
        &[],
    )?
    .with_observed_at_ms(tag_at)?;
    let page = page_commit_from_lease(lease, resource.clone(), page_at, vec![observation])?;
    snapshot.reconciled_page_commit(page, &[])?.commit(store).await?;
    Ok(())
}

async fn commit_consumer_detail(
    store: &PgStore,
    resource: &ResourceKey,
    page_sweep: &str,
    page_at: i64,
    listing_at: i64,
    detail_file: &[u8],
) -> TestResult<()> {
    let evidence = snapshot_evidence(detail_file)?;
    let page_file = snapshot_file_for_scope(
        resource,
        TagSource::Inline,
        page_at,
        page_sweep,
        &[("team", "inline-listing")],
        "example",
        "ListThings0",
    )?;
    let snapshot = read_snapshot(&page_file)?;
    let lease = seed_and_claim_page_scope(store, resource, page_sweep, page_at).await?;
    let listing = tag_observation(
        resource.clone(),
        TagSource::Inline,
        TagCoverage::Complete,
        &[("team", "inline-listing")],
    )?
    .with_observed_at_ms(listing_at)?;
    let page = page_commit_from_lease(lease, resource.clone(), page_at, vec![listing])?;
    snapshot.reconciled_page_commit(page, &evidence)?.commit(store).await?;
    Ok(())
}

async fn provenance(pool: &PgPool, resource: &ResourceKey) -> TestResult<Provenance> {
    Ok(sqlx::query_as(
        "SELECT selected_source,selected_sweep,selected_observed_at,observed_at,\
         payload_source,payload_sweep,last_complete_at \
         FROM inventory.tag_observations WHERE id=$1",
    )
    .bind(resource.id.as_str())
    .fetch_one(pool)
    .await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for disposable PostgreSQL 18+ databases"]
async fn newer_page_equal_event_preserves_selection_payload_and_watermark() -> TestResult {
    let (database, store, _) = fixture_store().await?;
    let pool = PgPool::connect(database.url()).await?;
    let resource = persisted_resource()?;
    commit_dedicated_child_scope(
        &store,
        resource.clone(),
        "ais17-boundary-base-equal",
        200,
        200,
        &[("team", "dedicated-event")],
        TagCoverage::Complete,
    )
    .await?;
    commit_inline_page(
        &store,
        &resource,
        "ais17-boundary-newer-page-equal",
        201,
        200,
        "inline-equal-event",
    )
    .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "dedicated-event".to_owned())]
    );
    assert_eq!(
        provenance(&pool, &resource).await?,
        (
            "dedicated".into(),
            "ais17-boundary-base-equal".into(),
            Some(200),
            200,
            "dedicated".into(),
            "ais17-boundary-base-equal".into(),
            Some(200),
        )
    );
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for disposable PostgreSQL 18+ databases"]
async fn committed_dedicated_detail_wins_at_consumer_boundary() -> TestResult {
    let (database, store, _) = fixture_store().await?;
    let pool = PgPool::connect(database.url()).await?;
    let resource = persisted_resource()?;
    let detail_sweep = "ais17-boundary-committed-detail";
    commit_dedicated_child_scope(
        &store,
        resource.clone(),
        detail_sweep,
        100,
        100,
        &[("team", "detail-100")],
        TagCoverage::Complete,
    )
    .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "detail-100".to_owned())]
    );
    let detail = snapshot_file_for_scope(
        &resource,
        TagSource::Dedicated,
        101,
        detail_sweep,
        &[("team", "detail-101")],
        "example",
        "ListThings0",
    )?;
    commit_consumer_detail(
        &store,
        &resource,
        "ais17-boundary-detail-consumer",
        101,
        100,
        &detail,
    )
    .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "detail-101".to_owned())]
    );
    assert_eq!(
        provenance(&pool, &resource).await?,
        (
            "dedicated".into(),
            detail_sweep.into(),
            Some(101),
            101,
            "dedicated".into(),
            detail_sweep.into(),
            Some(101),
        )
    );
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for disposable PostgreSQL 18+ databases"]
async fn newer_page_older_event_preserves_selection_payload_and_watermark() -> TestResult {
    let (database, store, _) = fixture_store().await?;
    let pool = PgPool::connect(database.url()).await?;
    let resource = persisted_resource()?;
    commit_dedicated_child_scope(
        &store,
        resource.clone(),
        "ais17-boundary-base-older",
        200,
        201,
        &[("team", "dedicated-newer-event")],
        TagCoverage::Complete,
    )
    .await?;
    commit_inline_page(
        &store,
        &resource,
        "ais17-boundary-newer-page-older",
        201,
        200,
        "inline-older-event",
    )
    .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "dedicated-newer-event".to_owned())]
    );
    assert_eq!(
        provenance(&pool, &resource).await?,
        (
            "dedicated".into(),
            "ais17-boundary-base-older".into(),
            Some(201),
            200,
            "dedicated".into(),
            "ais17-boundary-base-older".into(),
            Some(201),
        )
    );
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

async fn commit_same_sweep_dedicated(
    store: &PgStore,
    resource: &ResourceKey,
    sweep: &str,
) -> TestResult {
    let lease = inline_root_dedicated_child_lease(
        store,
        resource,
        sweep,
        100,
        100,
        "inline-100",
    )
    .await?;
    let detail = snapshot_file_for_scope(
        resource,
        TagSource::Dedicated,
        99,
        sweep,
        &[("team", "dedicated-99")],
        "example",
        "ListThings0",
    )?;
    let evidence = snapshot_evidence(&detail)?;
    let page_file = snapshot_file_for_scope(
        resource,
        TagSource::Inline,
        100,
        sweep,
        &[("team", "inline-100")],
        "example",
        "ListThings0",
    )?;
    let snapshot = read_snapshot(&page_file)?;
    let listing = tag_observation(
        resource.clone(),
        TagSource::Inline,
        TagCoverage::Complete,
        &[("team", "inline-100")],
    )?
    .with_observed_at_ms(100)?;
    let page = page_commit_from_lease(lease, resource.clone(), 100, vec![listing])?;
    snapshot
        .reconciled_page_commit(page, &evidence)?
        .commit(store)
        .await?;
    Ok(())
}

async fn assert_boundary(
    pool: &PgPool,
    resource: &ResourceKey,
    tags: &[(&str, &str)],
    expected_provenance: Provenance,
    coverage: (&str, &str, &str),
) -> TestResult {
    let expected_tags = tags
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect::<Vec<_>>();
    assert_eq!(durable_tags(pool, resource).await?, expected_tags);
    assert_eq!(provenance(pool, resource).await?, expected_provenance);
    assert_eq!(
        durable_coverage(pool, resource).await?,
        (
            coverage.0.to_owned(),
            coverage.1.to_owned(),
            coverage.2.to_owned(),
        )
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for disposable PostgreSQL 18+ databases"]
async fn cross_sweep_equal_event_partial_to_complete_retains_prior_record() -> TestResult {
    let (database, store, _) = fixture_store().await?;
    let pool = PgPool::connect(database.url()).await?;
    let resource = persisted_resource()?;
    commit_dedicated_child_scope(
        &store,
        resource.clone(),
        "ais17-boundary-partial-base",
        90,
        90,
        &[("team", "complete-90")],
        TagCoverage::Complete,
    )
    .await?;
    commit_dedicated_child_scope(
        &store,
        resource.clone(),
        "ais17-boundary-partial-100",
        100,
        100,
        &[],
        TagCoverage::Partial,
    )
    .await?;
    commit_inline_page(
        &store,
        &resource,
        "ais17-boundary-partial-equal-consumer",
        101,
        100,
        "equal-complete-100",
    )
    .await?;
    assert_boundary(
        &pool,
        &resource,
        &[("team", "complete-90")],
        (
            "dedicated".into(),
            "ais17-boundary-partial-100".into(),
            Some(100),
            100,
            "dedicated".into(),
            "ais17-boundary-partial-base".into(),
            Some(90),
        ),
        (
            "partial",
            "partial",
            "ais17-boundary-partial-100",
        ),
    )
    .await?;
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for disposable PostgreSQL 18+ databases"]
async fn cross_sweep_equal_event_complete_to_failed_retains_prior_record() -> TestResult {
    let (database, store, _) = fixture_store().await?;
    let pool = PgPool::connect(database.url()).await?;
    let resource = persisted_resource()?;
    commit_dedicated_child_scope(
        &store,
        resource.clone(),
        "ais17-boundary-failed-base",
        100,
        100,
        &[("team", "complete-100")],
        TagCoverage::Complete,
    )
    .await?;
    commit_failed_inline_page(
        &store,
        &resource,
        "ais17-boundary-failed-equal-consumer",
        101,
        100,
    )
    .await?;
    assert_boundary(
        &pool,
        &resource,
        &[("team", "complete-100")],
        (
            "dedicated".into(),
            "ais17-boundary-failed-base".into(),
            Some(100),
            100,
            "dedicated".into(),
            "ais17-boundary-failed-base".into(),
            Some(100),
        ),
        (
            "complete",
            "complete",
            "ais17-boundary-failed-base",
        ),
    )
    .await?;
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for disposable PostgreSQL 18+ databases"]
async fn same_sweep_authenticated_dedicated_supersedes_with_high_water() -> TestResult {
    let (database, store, _) = fixture_store().await?;
    let pool = PgPool::connect(database.url()).await?;
    let resource = persisted_resource()?;
    let sweep = "ais17-boundary-same-sweep-rank";
    commit_same_sweep_dedicated(&store, &resource, sweep).await?;
    assert_boundary(
        &pool,
        &resource,
        &[("team", "dedicated-99")],
        (
            "dedicated".into(),
            sweep.into(),
            Some(99),
            100,
            "dedicated".into(),
            sweep.into(),
            Some(100),
        ),
        ("complete", "complete", sweep),
    )
    .await?;
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}
