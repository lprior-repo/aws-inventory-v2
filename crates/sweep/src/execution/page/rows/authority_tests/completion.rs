use super::*;
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_equivalent_contexts_when_empty_and_positive_complete_in_either_order_then_no_transient_tombstone_or_first_seen_reset()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    for positive_first in [false, true] {
        let (database, store, pool) = store_with_reader(&catalog).await?;
        single(&store, &catalog, "initial", 0, true, 1).await?;
        let original = crate::test_store::projection_resource(&store, &key()?)
            .await?
            .ok_or("initial resource absent")?;
        let original_seen = first_seen(&pool).await?;
        single(&store, &catalog, "missing-once", 1, false, 3).await?;
        assert_eq!(ownership(&pool).await?, (1, 1));
        let (first, second) = pair(&store, "duplicate-positive", 2, 5).await?;
        let observations = if positive_first {
            vec![portal_observation(&catalog, "GetPortal", PORTAL, "stable")?]
        } else {
            Vec::new()
        };
        page(&store, first, observations, Vec::new(), 6).await?;
        assert!(
            crate::test_store::projection_resource(&store, &key()?)
                .await?
                .is_some(),
            "resource transiently tombstoned"
        );
        assert_eq!(first_seen(&pool).await?, original_seen);
        let observations = if positive_first {
            Vec::new()
        } else {
            vec![portal_observation(&catalog, "GetPortal", PORTAL, "stable")?]
        };
        page(&store, second, observations, Vec::new(), 7).await?;
        assert_eq!(
            crate::test_store::projection_resource(&store, &key()?)
                .await?
                .ok_or("positive resource absent")?,
            original
        );
        assert_eq!(first_seen(&pool).await?, original_seen);
        assert_eq!(ownership(&pool).await?, (1, 0));
        let (first, second) = pair(&store, "duplicate-missing-one", 4, 8).await?;
        page(&store, first, Vec::new(), Vec::new(), 9).await?;
        assert_eq!(ownership(&pool).await?, (1, 0));
        page(&store, second, Vec::new(), Vec::new(), 10).await?;
        assert_eq!(ownership(&pool).await?, (1, 1));
        let (first, second) = pair(&store, "duplicate-missing-two", 6, 11).await?;
        page(&store, first, Vec::new(), Vec::new(), 12).await?;
        assert!(
            crate::test_store::projection_resource(&store, &key()?)
                .await?
                .is_some()
        );
        page(&store, second, Vec::new(), Vec::new(), 13).await?;
        assert!(
            crate::test_store::projection_resource(&store, &key()?)
                .await?
                .is_none()
        );
        store.close().await;
        pool.close().await;
        database.finish().await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_equivalent_partial_and_complete_executions_when_sweep_drains_then_partial_blocks_negative_authority()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    single(&store, &catalog, "initial", 0, true, 1).await?;
    single(&store, &catalog, "missing-once", 1, false, 3).await?;
    let (complete, partial) = pair(&store, "partial-and-complete", 2, 5).await?;
    page(&store, complete, Vec::new(), Vec::new(), 6).await?;
    store
        .finish_scope(partial, ScopeOutcome::Partial, 7, None)
        .await?;
    assert!(
        crate::test_store::projection_resource(&store, &key()?)
            .await?
            .is_some()
    );
    assert_eq!(ownership(&pool).await?, (1, 1));
    single(&store, &catalog, "actual-second-miss", 4, false, 8).await?;
    assert!(
        crate::test_store::projection_resource(&store, &key()?)
            .await?
            .is_none()
    );
    store.close().await;
    pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_pending_parent_discovery_when_late_equivalent_positive_context_is_admitted_then_absence_waits_for_its_completion()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    single(&store, &catalog, "initial", 0, true, 1).await?;
    let original_seen = first_seen(&pool).await?;
    single(&store, &catalog, "missing-once", 1, false, 3).await?;
    let sweep = SweepId::new("late-discovery".to_owned())?;
    store
        .seed_works(&[contextual_work(&sweep, 2, None)?])
        .await?;
    let root = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("workspaces-web")?,
        OperationId::parse("ListPortals")?,
        None,
    )?;
    store
        .seed_works(&[WorkSpec::new(
            sweep.clone(),
            root,
            None,
            Record::encode(&Value::Map(BTreeMap::new()))?.into_bytes(),
        )?])
        .await?;
    let left = store
        .claim(&sweep, 5, 10_000)
        .await?
        .ok_or("first pending lease absent")?;
    let right = store
        .claim(&sweep, 5, 10_000)
        .await?
        .ok_or("second pending lease absent")?;
    let (empty, discovery) = if left.scope().operation().as_str() == "GetPortal" {
        (left, right)
    } else {
        (right, left)
    };
    page(&store, empty, Vec::new(), Vec::new(), 6).await?;
    assert!(
        crate::test_store::projection_resource(&store, &key()?)
            .await?
            .is_some(),
        "resource deleted before discovery"
    );
    assert_eq!(first_seen(&pool).await?, original_seen);
    page(
        &store,
        discovery,
        vec![portal_observation(
            &catalog,
            "ListPortals",
            PORTAL,
            "stable",
        )?],
        vec![contextual_work(&sweep, 3, None)?],
        7,
    )
    .await?;
    let late = store
        .claim(&sweep, 8, 10_000)
        .await?
        .ok_or("late positive context absent")?;
    page(
        &store,
        late,
        vec![portal_observation(&catalog, "GetPortal", PORTAL, "stable")?],
        Vec::new(),
        9,
    )
    .await?;
    assert!(
        crate::test_store::projection_resource(&store, &key()?)
            .await?
            .is_some(),
        "late positive lost"
    );
    assert_eq!(first_seen(&pool).await?, original_seen);
    store.close().await;
    pool.close().await;
    database.finish().await?;
    Ok(())
}
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_multiple_parent_and_root_owners_when_parent_retires_then_child_keeps_live_lower_facets_and_origin_links_detach()
-> TestResult {
    const PARENT_ONE: &str = "arn:aws:workspaces-web:us-east-1:123456789012:portal/parent-1";
    const PARENT_TWO: &str = "arn:aws:workspaces-web:us-east-1:123456789012:portal/parent-2";
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    persist(&store, &catalog, "ListPortals", json!({"portals":[
        {"portalArn":PARENT_ONE}, {"portalArn":PARENT_TWO}, {"portalArn":PORTAL,"displayName":"root"}
    ]}), 1).await?;
    let original_seen = first_seen(&pool).await?;
    let mut one = key()?;
    one.id = ResourceId::parse(PARENT_ONE)?;
    let mut two = key()?;
    two.id = ResourceId::parse(PARENT_TWO)?;
    parent_detail(
        &store,
        &catalog,
        &one,
        "one-detail",
        0,
        Some("parent-one"),
        2,
    )
    .await?;
    parent_detail(
        &store,
        &catalog,
        &two,
        "two-detail",
        1,
        Some("parent-two"),
        4,
    )
    .await?;
    assert_eq!(
        field(&state(&pool, &catalog).await?.0, 3)?,
        Some(Value::Text("parent-two".to_owned()))
    );
    let surviving =
        json!({"portals":[{"portalArn":PARENT_ONE},{"portalArn":PORTAL,"displayName":"root"}]});
    persist(&store, &catalog, "ListPortals", surviving.clone(), 6).await?;
    store.close().await;
    pool.close().await;
    let reopened = crate::test_store::open(&database).await?;
    let pool = crate::test_store::reader(&database).await?;
    persist(&reopened, &catalog, "ListPortals", surviving, 7).await?;
    assert!(
        crate::test_store::projection_resource(&reopened, &two)
            .await?
            .is_none()
    );
    let child = crate::test_store::projection_resource(&reopened, &key()?)
        .await?
        .ok_or("independently owned child deleted")?;
    assert_eq!(first_seen(&pool).await?, original_seen);
    // Retiring the parent detaches the link. Its child's detail scope has
    // supplied no evidence of absence yet.
    assert_eq!(child.name.as_deref(), Some("parent-two"));
    assert_eq!(
        field(&state(&pool, &catalog).await?.0, 3)?,
        Some(Value::Text("parent-two".to_owned()))
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM resource_parents WHERE parent_id=$1 AND child_id=$2"
        )
        .bind(PARENT_TWO)
        .bind(PORTAL)
        .fetch_one(&pool)
        .await?,
        0
    );
    parent_detail(&reopened, &catalog, &two, "two-miss-once", 2, None, 8).await?;
    assert_eq!(
        field(&state(&pool, &catalog).await?.0, 3)?,
        Some(Value::Text("parent-two".to_owned()))
    );
    parent_detail(&reopened, &catalog, &two, "two-miss-twice", 3, None, 10).await?;
    let child = crate::test_store::projection_resource(&reopened, &key()?)
        .await?
        .ok_or("surviving parent's child deleted")?;
    assert_eq!(child.name.as_deref(), Some("parent-one"));
    assert_eq!(
        field(&state(&pool, &catalog).await?.0, 3)?,
        Some(Value::Text("parent-one".to_owned()))
    );
    parent_detail(&reopened, &catalog, &one, "one-miss-once", 4, None, 12).await?;
    parent_detail(&reopened, &catalog, &one, "one-miss-twice", 5, None, 14).await?;
    assert_eq!(
        crate::test_store::projection_resource(&reopened, &key()?)
            .await?
            .ok_or("root-owned child deleted")?
            .name
            .as_deref(),
        Some("root")
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_parents WHERE child_id=$1")
            .bind(PORTAL)
            .fetch_one(&pool)
            .await?,
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM resource_scopes WHERE id=$1 AND missing_complete<2"
        )
        .bind(PORTAL)
        .fetch_one(&pool)
        .await?,
        1
    );
    let child_only = json!({"portals":[{"portalArn":PORTAL,"displayName":"root"}]});
    persist(&reopened, &catalog, "ListPortals", child_only.clone(), 16).await?;
    persist(&reopened, &catalog, "ListPortals", child_only, 17).await?;
    assert!(
        crate::test_store::projection_resource(&reopened, &one)
            .await?
            .is_none()
    );
    let child = crate::test_store::projection_resource(&reopened, &key()?)
        .await?
        .ok_or("detached root-owned child deleted")?;
    assert_eq!(first_seen(&pool).await?, original_seen);
    assert_eq!(child.name.as_deref(), Some("root"));
    assert_eq!(
        crate::test_store::projection_resources(&reopened, None, 100)
            .await?
            .len(),
        1
    );
    reopened.close().await;
    pool.close().await;
    database.finish().await?;
    Ok(())
}
