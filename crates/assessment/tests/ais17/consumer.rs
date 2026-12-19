use super::*;
async fn commit_snapshot(
    store: &PgStore,
    resource: ResourceKey,
    sweep: &str,
    observed_at_ms: i64,
    page_tags: Vec<TagObservation>,
    snapshot_file: &[u8],
) -> TestResult<()> {
    let snapshot = read_snapshot(snapshot_file)?;
    let page = page_commit(store, resource, sweep, observed_at_ms, page_tags).await?;
    snapshot
        .reconciled_page_commit(page, &[])?
        .commit(store)
        .await?;
    Ok(())
}

async fn commit_complete_snapshot(
    store: &PgStore,
    resource: ResourceKey,
    sweep: &str,
    observed_at_ms: i64,
    source: TagSource,
    evidence_tags: &[(&str, &str)],
    page_tags: &[(&str, &str)],
) -> TestResult<()> {
    let file = snapshot_file_for_scope(
        &resource,
        source,
        observed_at_ms,
        sweep,
        evidence_tags,
        "example",
        "ListThings0",
    )?;
    let tags = vec![tag_observation(
        resource.clone(),
        TagSource::Inline,
        TagCoverage::Complete,
        page_tags,
    )?];
    commit_snapshot(store, resource, sweep, observed_at_ms, tags, &file).await
}

async fn commit_adverse_snapshot(
    store: &PgStore,
    resource: ResourceKey,
    sweep: &str,
    page_at: i64,
    detail_at: i64,
    coverage: TagCoverage,
    detail_tags: &[(&str, &str)],
) -> TestResult<()> {
    let detail = TagHistory::new(
        resource.clone(),
        coverage,
        TagSource::Dedicated,
        detail_at,
        Some(page_at),
        detail_tags
            .iter()
            .map(|&(key, value)| TagPair { key, value })
            .collect(),
    )?;
    let file = snapshot_file_from_histories_for_scope(
        std::slice::from_ref(&detail),
        sweep,
        "example",
        "ListThings0",
    )?;
    let page_tags = vec![tag_observation(
        resource.clone(),
        TagSource::Inline,
        TagCoverage::Complete,
        &[("team", "page")],
    )?];
    commit_snapshot(store, resource, sweep, page_at, page_tags, &file).await
}

async fn assert_persisted_tags(
    pool: &PgPool,
    resource: &ResourceKey,
    expected: &[(&str, &str)],
) -> TestResult<()> {
    let expected = expected
        .iter()
        .map(|&(key, value)| (key.to_owned(), value.to_owned()))
        .collect::<Vec<_>>();
    assert_eq!(durable_tags(pool, resource).await?, expected);
    Ok(())
}

async fn commit_snapshot_with_detail_evidence(
    store: &PgStore,
    resource: &ResourceKey,
    page_sweep: &str,
    page_at: i64,
    detail_file: &[u8],
) -> TestResult<()> {
    let evidence = snapshot_evidence(detail_file)?;
    let page_file = snapshot_file_for_scope(
        resource,
        TagSource::Inline,
        page_at,
        page_sweep,
        &[("team", "inline")],
        "example",
        "ListThings0",
    )?;
    let snapshot = read_snapshot(&page_file)?;
    let lease = seed_and_claim_page_scope(store, resource, page_sweep, page_at).await?;
    let page = page_commit_from_lease(
        lease,
        resource.clone(),
        page_at,
        vec![tag_observation(
            resource.clone(),
            TagSource::Inline,
            TagCoverage::Complete,
            &[("team", "inline")],
        )?],
    )?;
    snapshot
        .reconciled_page_commit(page, &evidence)?
        .commit(store)
        .await?;
    Ok(())
}

async fn establish_durable_success(
    store: &PgStore,
    pool: &PgPool,
    resource: &ResourceKey,
) -> TestResult<()> {
    commit_complete_snapshot(
        store,
        resource.clone(),
        "ais17-consuming-valid",
        100,
        TagSource::Dedicated,
        &[("existing-only", "preserve"), ("team", "accepted")],
        &[("team", "inline")],
    )
    .await?;
    assert_persisted_tags(
        pool,
        resource,
        &[("existing-only", "preserve"), ("team", "accepted")],
    )
    .await
}

async fn verify_adverse_preservation(
    store: &PgStore,
    pool: &PgPool,
    resource: &ResourceKey,
    sweep: &str,
    page_at: i64,
    detail_at: i64,
    coverage: TagCoverage,
    coverage_name: &str,
    expected_tags: &[(&str, &str)],
) -> TestResult<()> {
    commit_adverse_snapshot(
        store,
        resource.clone(),
        sweep,
        page_at,
        detail_at,
        coverage,
        &[],
    )
    .await?;
    assert_eq!(
        durable_coverage(pool, resource).await?,
        (
            coverage_name.to_owned(),
            coverage_name.to_owned(),
            sweep.to_owned()
        )
    );
    assert_persisted_tags(pool, resource, expected_tags).await
}

async fn recover_durable_tags(
    store: &PgStore,
    pool: &PgPool,
    resource: &ResourceKey,
) -> TestResult<()> {
    commit_complete_snapshot(
        store,
        resource.clone(),
        "ais17-consuming-recovery",
        105,
        TagSource::Dedicated,
        &[("recovered-only", "yes"), ("team", "recovered")],
        &[("team", "inline-recovery")],
    )
    .await?;
    assert_persisted_tags(
        pool,
        resource,
        &[("recovered-only", "yes"), ("team", "recovered")],
    )
    .await
}

async fn clear_durable_tags(
    store: &PgStore,
    pool: &PgPool,
    resource: &ResourceKey,
) -> TestResult<()> {
    commit_complete_snapshot(
        store,
        resource.clone(),
        "ais17-consuming-empty",
        106,
        TagSource::Dedicated,
        &[],
        &[("team", "inline"), ("legacy", "also-remove")],
    )
    .await?;
    assert_persisted_tags(pool, resource, &[]).await?;
    assert_eq!(
        durable_coverage(pool, resource).await?,
        (
            "complete".to_owned(),
            "complete".to_owned(),
            "ais17-consuming-empty".to_owned()
        )
    );
    Ok(())
}

async fn reopen_and_verify_empty(
    database: &TestDatabase,
    store: PgStore,
    pool: &PgPool,
    resource: &ResourceKey,
    catalog: &[u8],
) -> TestResult<()> {
    store.close().await;
    let runtime = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(catalog)?;
    let reopened = PgStore::open(
        &DatabaseUrl::parse(database.url())?,
        PgWriteConfig::default(),
        &runtime,
    )
    .await?;
    assert_persisted_tags(pool, resource, &[]).await?;
    assert_eq!(
        durable_coverage(pool, resource).await?,
        (
            "complete".to_owned(),
            "complete".to_owned(),
            "ais17-consuming-empty".to_owned()
        )
    );
    reopened.close().await;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for disposable PostgreSQL 18+ databases"]
async fn consuming_page_denial_preserves_tags_then_recovers_and_clears() -> TestResult {
    let (database, store, catalog) = fixture_store().await?;
    let pool = PgPool::connect(database.url()).await?;
    let resource = persisted_resource()?;
    establish_durable_success(&store, &pool, &resource).await?;
    let previous = [("existing-only", "preserve"), ("team", "accepted")];
    verify_adverse_preservation(
        &store,
        &pool,
        &resource,
        "ais17-consuming-failure",
        101,
        102,
        TagCoverage::Failed,
        "failed",
        &previous,
    )
    .await?;
    verify_adverse_preservation(
        &store,
        &pool,
        &resource,
        "ais17-consuming-unobserved",
        103,
        104,
        TagCoverage::Unobserved,
        "unobserved",
        &previous,
    )
    .await?;
    recover_durable_tags(&store, &pool, &resource).await?;
    clear_durable_tags(&store, &pool, &resource).await?;
    reopen_and_verify_empty(&database, store, &pool, &resource, &catalog).await?;
    pool.close().await;
    database.finish().await?;
    Ok(())
}

async fn reject_foreign_region_page_scope(
    store: &PgStore,
    snapshot: &Snapshot<'_>,
    resource: &ResourceKey,
    sweep: &str,
    observed_at_ms: i64,
) -> TestResult<inventory_engine::inventory::WorkLease> {
    let sweep_id = SweepId::new(sweep.to_owned())?;
    store
        .create_sweep_manifest(&sweep_id, resource.account.as_str())
        .await?;
    let scope = ScopeKey::new(
        resource.account.clone(),
        resource.region.clone(),
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?;
    store
        .seed_works(&[WorkSpec::new(sweep_id.clone(), scope, None, Vec::new())?])
        .await?;
    let lease = store
        .claim(&sweep_id, observed_at_ms, 10_000)
        .await?
        .ok_or("missing valid page lease")?;
    let foreign_resource = ResourceKey {
        region: Region::parse("us-west-2")?,
        ..resource.clone()
    };
    let mut foreign_page =
        page_commit_from_lease(lease.clone(), resource.clone(), observed_at_ms, Vec::new())?;
    foreign_page.tags.push(tag_observation(
        foreign_resource,
        TagSource::Inline,
        TagCoverage::Complete,
        &[],
    )?);
    assert!(matches!(
        snapshot.reconciled_page_commit(foreign_page, &[]),
        Err(TagReconcileError::ScopeContextMismatch)
    ));
    Ok(lease)
}

async fn seed_and_claim_page_scope(
    store: &PgStore,
    resource: &ResourceKey,
    sweep: &str,
    now_ms: i64,
) -> TestResult<inventory_engine::inventory::WorkLease> {
    let sweep_id = SweepId::new(sweep.to_owned())?;
    store
        .create_sweep_manifest(&sweep_id, resource.account.as_str())
        .await?;
    store
        .seed_works(&[WorkSpec::new(
            sweep_id.clone(),
            ScopeKey::new(
                resource.account.clone(),
                resource.region.clone(),
                ServiceId::parse("example")?,
                OperationId::parse("ListThings0")?,
                None,
            )?,
            None,
            Vec::new(),
        )?])
        .await?;
    Ok(store
        .claim(&sweep_id, now_ms, 10_000)
        .await?
        .ok_or("missing page lease")?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for disposable PostgreSQL 18+ databases"]
async fn equal_watermark_newer_detail_persists_its_event_time_and_old_page_replay_is_rejected()
-> TestResult {
    let (database, store, _) = fixture_store().await?;
    let pool = PgPool::connect(database.url()).await?;
    let resource = persisted_resource()?;
    commit_complete_snapshot(
        &store,
        resource.clone(),
        "ais17-page-100",
        100,
        TagSource::Inline,
        &[("team", "inline-100")],
        &[("team", "inline-100")],
    )
    .await?;
    let detail = snapshot_file_for_scope(
        &resource,
        TagSource::Dedicated,
        101,
        "ais17-detail-sweep-101",
        &[("team", "detail-101")],
        "example",
        "ListThings0",
    )?;
    commit_snapshot_with_detail_evidence(&store, &resource, "ais17-page-100-detail", 100, &detail)
        .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "detail-101".to_owned())]
    );
    let selected: (Option<i64>, i64, Option<i64>, String, String) = sqlx::query_as(
        "SELECT selected_observed_at,observed_at,last_complete_at,selected_sweep,payload_sweep FROM inventory.tag_observations WHERE id=$1",
    ).bind(resource.id.as_str()).fetch_one(&pool).await?;
    assert_eq!(
        selected,
        (
            Some(101),
            100,
            Some(101),
            "ais17-detail-sweep-101".into(),
            "ais17-detail-sweep-101".into()
        )
    );
    let stale_detail = snapshot_file_for_scope(
        &resource,
        TagSource::Dedicated,
        102,
        "ais17-stale-detail-102",
        &[("team", "stale-detail-102")],
        "example",
        "ListThings0",
    )?;
    commit_snapshot_with_detail_evidence(&store, &resource, "ais17-page-99", 99, &stale_detail)
        .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "detail-101".to_owned())]
    );
    let retained: (Option<i64>, i64, Option<i64>, String, String) = sqlx::query_as(
        "SELECT selected_observed_at,observed_at,last_complete_at,selected_sweep,payload_sweep FROM inventory.tag_observations WHERE id=$1",
    ).bind(resource.id.as_str()).fetch_one(&pool).await?;
    assert_eq!(retained, selected);
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for disposable PostgreSQL 18+ databases"]
async fn equal_page_watermark_persists_newer_detail_time_and_rejects_old_page_replay() -> TestResult
{
    let (database, store, _) = fixture_store().await?;
    let pool = PgPool::connect(database.url()).await?;
    let resource = persisted_resource()?;
    commit_complete_snapshot(
        &store,
        resource.clone(),
        "ais17-page-100",
        100,
        TagSource::Inline,
        &[("team", "initial")],
        &[("team", "initial")],
    )
    .await?;
    let detail = snapshot_file_for_scope(
        &resource,
        TagSource::Dedicated,
        101,
        "ais17-detail-101",
        &[("team", "detail")],
        "example",
        "ListThings0",
    )?;
    commit_snapshot_with_detail_evidence(&store, &resource, "ais17-page-100-detail", 100, &detail)
        .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "detail".to_owned())]
    );
    let selected: (Option<i64>, i64, Option<i64>, String, String) = sqlx::query_as(
        "SELECT selected_observed_at,observed_at,last_complete_at,selected_sweep,payload_sweep FROM inventory.tag_observations WHERE id=$1",
    ).bind(resource.id.as_str()).fetch_one(&pool).await?;
    assert_eq!(
        selected,
        (
            Some(101),
            100,
            Some(101),
            "ais17-detail-101".into(),
            "ais17-detail-101".into()
        )
    );
    let replay_file = snapshot_file_for_scope(
        &resource,
        TagSource::Inline,
        102,
        "ais17-page-99-replay",
        &[("team", "replay")],
        "example",
        "ListThings0",
    )?;
    let replay_snapshot = read_snapshot(&replay_file)?;
    let replay_page = page_commit(
        &store,
        resource.clone(),
        "ais17-page-99-replay",
        99,
        vec![
            tag_observation(
                resource.clone(),
                TagSource::Inline,
                TagCoverage::Complete,
                &[("team", "replay")],
            )?
            .with_observed_at_ms(102)?,
        ],
    )
    .await?;
    replay_snapshot
        .reconciled_page_commit(replay_page, &[])?
        .commit(&store)
        .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "detail".to_owned())]
    );
    let retained: (Option<i64>, i64, Option<i64>, String, String) = sqlx::query_as(
        "SELECT selected_observed_at,observed_at,last_complete_at,selected_sweep,payload_sweep FROM inventory.tag_observations WHERE id=$1",
    ).bind(resource.id.as_str()).fetch_one(&pool).await?;
    assert_eq!(retained, selected);
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL for disposable PostgreSQL 18+ databases"]
async fn consuming_page_sweep_ties_prefer_same_sweep_and_reject_older_sweep() -> TestResult {
    let (database, store, _) = fixture_store().await?;
    let pool = PgPool::connect(database.url()).await?;
    let resource = persisted_resource()?;
    commit_complete_snapshot(
        &store,
        resource.clone(),
        "ais17-sweep-current",
        200,
        TagSource::Dedicated,
        &[("team", "same-sweep")],
        &[("team", "listing")],
    )
    .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "same-sweep".to_owned())]
    );
    let old_file = snapshot_file_for_scope(
        &resource,
        TagSource::Dedicated,
        200,
        "ais17-sweep-old",
        &[("team", "old-sweep")],
        "example",
        "ListThings0",
    )?;
    let old_evidence = snapshot_evidence(&old_file)?;
    let current_file = snapshot_file_for_scope(
        &resource,
        TagSource::Inline,
        200,
        "ais17-sweep-rejected",
        &[("team", "new-page")],
        "example",
        "ListThings0",
    )?;
    let current_snapshot = read_snapshot(&current_file)?;
    let accepted_lease = reject_foreign_region_page_scope(
        &store,
        &current_snapshot,
        &resource,
        "ais17-sweep-rejected",
        200,
    )
    .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "same-sweep".to_owned())]
    );
    let page = page_commit_from_lease(
        accepted_lease,
        resource.clone(),
        200,
        vec![tag_observation(
            resource.clone(),
            TagSource::Inline,
            TagCoverage::Complete,
            &[("team", "new-page")],
        )?],
    )?;
    current_snapshot
        .reconciled_page_commit(page, &old_evidence)?
        .commit(&store)
        .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "same-sweep".to_owned())]
    );
    let conflicting_same_time_file = snapshot_file_for_scope(
        &resource,
        TagSource::Inline,
        200,
        "ais17-sweep-conflict",
        &[("team", "same-time-conflict")],
        "example",
        "ListThings0",
    )?;
    let conflicting_snapshot = read_snapshot(&conflicting_same_time_file)?;
    let conflicting_lease =
        seed_and_claim_page_scope(&store, &resource, "ais17-sweep-conflict", 200).await?;
    let conflicting_page = page_commit_from_lease(
        conflicting_lease,
        resource.clone(),
        200,
        vec![tag_observation(
            resource.clone(),
            TagSource::Inline,
            TagCoverage::Complete,
            &[("team", "same-time-conflict")],
        )?],
    )?;
    conflicting_snapshot
        .reconciled_page_commit(conflicting_page, &[])?
        .commit(&store)
        .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "same-sweep".to_owned())]
    );
    let stale_tie_provenance: (String, String, Option<i64>, i64, Option<i64>) = sqlx::query_as(
        "SELECT selected_source,payload_source,selected_observed_at,observed_at,last_complete_at FROM inventory.tag_observations WHERE id=$1",
    )
    .bind(resource.id.as_str())
    .fetch_one(&pool)
    .await?;
    assert_eq!(
        stale_tie_provenance,
        (
            "dedicated".into(),
            "dedicated".into(),
            Some(200),
            200,
            Some(200)
        )
    );
    let later_event = snapshot_file_for_scope(
        &resource,
        TagSource::Inline,
        201,
        "ais17-sweep-later-event",
        &[("team", "event-201")],
        "example",
        "ListThings0",
    )?;
    let later_event_snapshot = read_snapshot(&later_event)?;
    let event_lease =
        seed_and_claim_page_scope(&store, &resource, "ais17-sweep-later-event", 201).await?;
    let event_page = page_commit_from_lease(
        event_lease,
        resource.clone(),
        200,
        vec![
            tag_observation(
                resource.clone(),
                TagSource::Inline,
                TagCoverage::Complete,
                &[("team", "event-201")],
            )?
            .with_observed_at_ms(201)?,
        ],
    )?;
    later_event_snapshot
        .reconciled_page_commit(event_page, &[])?
        .commit(&store)
        .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "event-201".to_owned())]
    );
    let event_provenance: (String, String, Option<i64>, i64, Option<i64>) = sqlx::query_as(
        "SELECT selected_source,payload_source,selected_observed_at,observed_at,last_complete_at FROM inventory.tag_observations WHERE id=$1",
    )
    .bind(resource.id.as_str())
    .fetch_one(&pool)
    .await?;
    assert_eq!(
        event_provenance,
        ("inline".into(), "inline".into(), Some(201), 200, Some(201))
    );
    let old_page_event = snapshot_file_for_scope(
        &resource,
        TagSource::Inline,
        202,
        "ais17-sweep-old-page-event",
        &[("team", "event-202")],
        "example",
        "ListThings0",
    )?;
    let old_page_snapshot = read_snapshot(&old_page_event)?;
    let old_page_lease =
        seed_and_claim_page_scope(&store, &resource, "ais17-sweep-old-page-event", 199).await?;
    let old_page_commit = page_commit_from_lease(
        old_page_lease,
        resource.clone(),
        199,
        vec![
            tag_observation(
                resource.clone(),
                TagSource::Inline,
                TagCoverage::Complete,
                &[("team", "event-202")],
            )?
            .with_observed_at_ms(202)?,
        ],
    )?;
    old_page_snapshot
        .reconciled_page_commit(old_page_commit, &[])?
        .commit(&store)
        .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "event-201".to_owned())]
    );
    let old_page_provenance: (String, String, Option<i64>, i64, Option<i64>) = sqlx::query_as(
        "SELECT selected_source,payload_source,selected_observed_at,observed_at,last_complete_at FROM inventory.tag_observations WHERE id=$1",
    )
    .bind(resource.id.as_str())
    .fetch_one(&pool)
    .await?;
    assert_eq!(
        old_page_provenance,
        ("inline".into(), "inline".into(), Some(201), 200, Some(201))
    );
    let old_evidence_file = snapshot_file_for_scope(
        &resource,
        TagSource::Dedicated,
        200,
        "ais17-sweep-stale",
        &[("team", "stale-equal")],
        "example",
        "ListThings0",
    )?;
    let stale_evidence = snapshot_evidence(&old_evidence_file)?;
    let later_snapshot_file = snapshot_file_for_scope(
        &resource,
        TagSource::Inline,
        202,
        "ais17-sweep-newer",
        &[("team", "later-inline")],
        "example",
        "ListThings0",
    )?;
    let later_snapshot = read_snapshot(&later_snapshot_file)?;
    let later_lease =
        seed_and_claim_page_scope(&store, &resource, "ais17-sweep-newer", 201).await?;
    let later_page = page_commit_from_lease(
        later_lease,
        resource.clone(),
        202,
        vec![tag_observation(
            resource.clone(),
            TagSource::Inline,
            TagCoverage::Complete,
            &[("team", "later-inline")],
        )?],
    )?;
    later_snapshot
        .reconciled_page_commit(later_page, &stale_evidence)?
        .commit(&store)
        .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "later-inline".to_owned())]
    );
    let newer_detail = snapshot_file_for_scope(
        &resource,
        TagSource::Dedicated,
        203,
        "ais17-sweep-detail-newer",
        &[("team", "detail-203")],
        "example",
        "ListThings0",
    )?;
    let newer_detail_evidence = snapshot_evidence(&newer_detail)?;
    let tied_page_file = snapshot_file_for_scope(
        &resource,
        TagSource::Inline,
        202,
        "ais17-sweep-detail-page",
        &[("team", "inline-202")],
        "example",
        "ListThings0",
    )?;
    let tied_page_snapshot = read_snapshot(&tied_page_file)?;
    let detail_lease =
        seed_and_claim_page_scope(&store, &resource, "ais17-sweep-detail-page", 202).await?;
    let detail_page = page_commit_from_lease(
        detail_lease,
        resource.clone(),
        202,
        vec![tag_observation(
            resource.clone(),
            TagSource::Inline,
            TagCoverage::Complete,
            &[("team", "inline-202")],
        )?],
    )?;
    tied_page_snapshot
        .reconciled_page_commit(detail_page, &newer_detail_evidence)?
        .commit(&store)
        .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "detail-203".to_owned())]
    );
    let provenance: (Option<i64>, i64, Option<i64>, String, String, String) = sqlx::query_as(
        "SELECT selected_observed_at,observed_at,last_complete_at,selected_source,selected_sweep,dedicated_sweep FROM inventory.tag_observations WHERE id=$1",
    ).bind(resource.id.as_str()).fetch_one(&pool).await?;
    assert_eq!(
        provenance,
        (
            Some(203),
            202,
            Some(203),
            "dedicated".into(),
            "ais17-sweep-detail-newer".into(),
            "ais17-sweep-detail-newer".into()
        )
    );
    let invalid_old_page = snapshot_file_for_scope(
        &resource,
        TagSource::Dedicated,
        204,
        "ais17-sweep-old-page-detail",
        &[("team", "old-page-detail")],
        "example",
        "ListThings0",
    )?;
    let invalid_old_evidence = snapshot_evidence(&invalid_old_page)?;
    let invalid_page_file = snapshot_file_for_scope(
        &resource,
        TagSource::Inline,
        202,
        "ais17-sweep-detail-page-old-page",
        &[("team", "old-page-inline")],
        "example",
        "ListThings0",
    )?;
    let invalid_snapshot = read_snapshot(&invalid_page_file)?;
    let invalid_lease =
        seed_and_claim_page_scope(&store, &resource, "ais17-sweep-detail-page-old-page", 202)
            .await?;
    let invalid_page = page_commit_from_lease(
        invalid_lease,
        resource.clone(),
        199,
        vec![tag_observation(
            resource.clone(),
            TagSource::Inline,
            TagCoverage::Complete,
            &[("team", "old-page-inline")],
        )?],
    )?;
    invalid_snapshot
        .reconciled_page_commit(invalid_page, &invalid_old_evidence)?
        .commit(&store)
        .await?;
    assert_eq!(
        durable_tags(&pool, &resource).await?,
        vec![("team".to_owned(), "detail-203".to_owned())]
    );
    pool.close().await;
    database.finish().await?;
    Ok(())
}
