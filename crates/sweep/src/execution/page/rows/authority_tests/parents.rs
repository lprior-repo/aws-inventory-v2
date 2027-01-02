use super::*;

const PARENT_ONE: &str = "arn:aws:workspaces-web:us-east-1:123456789012:portal/parent-1";
const PARENT_TWO: &str = "arn:aws:workspaces-web:us-east-1:123456789012:portal/parent-2";

struct ParentDetailFixture<'a> {
    catalog: &'a RuntimeCatalog<'a>,
    parent: &'a ResourceKey,
    sweep: &'a str,
    ordinal: u32,
    name: Option<&'a str>,
    at: i64,
}

async fn parent_detail(store: &PgStore, fixture: &ParentDetailFixture<'_>) -> TestResult {
    let catalog = fixture.catalog;
    let parent = fixture.parent;
    let sweep = fixture.sweep;
    let ordinal = fixture.ordinal;
    let name = fixture.name;
    let at = fixture.at;
    let owned_sweep = SweepId::new(sweep.to_owned())?;
    let root = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("workspaces-web")?,
        OperationId::parse("ListPortals")?,
        None,
    )?;
    crate::test_store::seed_planned(
        store,
        &[WorkSpec::new(owned_sweep.clone(), root, None, Vec::new())?],
    )
    .await?;
    let root_lease = store
        .claim(&owned_sweep, at, 10_000)
        .await?
        .ok_or("portal root absent")?;
    let roots = vec![
        portal_observation(catalog, "ListPortals", PARENT_ONE, "parent-one")?,
        portal_observation(catalog, "ListPortals", PARENT_TWO, "parent-two")?,
        portal_observation(catalog, "ListPortals", PORTAL, "root")?,
    ];
    page(
        store,
        root_lease,
        roots,
        vec![contextual_work(
            &owned_sweep,
            ordinal,
            Some(parent.clone()),
        )?],
        at.saturating_add(1),
    )
    .await?;
    let lease = store
        .claim(&owned_sweep, at.saturating_add(2), 10_000)
        .await?
        .ok_or("parent-owned detail absent")?;
    let precedence = match parent.id.as_str() {
        PARENT_ONE => 10,
        PARENT_TWO => 20,
        _ => return Err("unknown parent fixture".into()),
    };
    let observations = name
        .map(|item_name| {
            portal_observation(catalog, "GetPortal", PORTAL, item_name)
                .map(|observation| observation.with_facet_precedence(precedence))
        })
        .transpose()?
        .into_iter()
        .collect();
    page(store, lease, observations, Vec::new(), at.saturating_add(1)).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_multiple_parent_and_root_owners_when_parent_retires_then_child_keeps_live_lower_facets_and_origin_links_detach()
-> TestResult {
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
        &ParentDetailFixture { catalog: &catalog, parent: &one, sweep: "one-detail", ordinal: 0, name: Some("parent-one"), at: 2 },
    )
    .await?;
    parent_detail(
        &store,
        &ParentDetailFixture { catalog: &catalog, parent: &two, sweep: "two-detail", ordinal: 1, name: Some("parent-two"), at: 4 },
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
    let resolved_pool = crate::test_store::reader(&database).await?;
    persist(&reopened, &catalog, "ListPortals", surviving, 7).await?;
    assert!(
        crate::test_store::projection_resource(&reopened, &two)
            .await?
            .is_none()
    );
    let child = crate::test_store::projection_resource(&reopened, &key()?)
        .await?
        .ok_or("independently owned child deleted")?;
    assert_eq!(first_seen(&resolved_pool).await?, original_seen);
    assert_eq!(child.name.as_deref(), Some("parent-two"));
    assert_eq!(
        field(&state(&resolved_pool, &catalog).await?.0, 3)?,
        Some(Value::Text("parent-two".to_owned()))
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM resource_parents WHERE parent_id=$1 AND child_id=$2"
        )
        .bind(PARENT_TWO)
        .bind(PORTAL)
        .fetch_one(&resolved_pool)
        .await?,
        0
    );
    parent_detail(&reopened, &ParentDetailFixture { catalog: &catalog, parent: &two, sweep: "two-miss-once", ordinal: 2, name: None, at: 8 }).await?;
    assert_eq!(
        field(&state(&resolved_pool, &catalog).await?.0, 3)?,
        Some(Value::Text("parent-two".to_owned()))
    );
    parent_detail(&reopened, &ParentDetailFixture { catalog: &catalog, parent: &two, sweep: "two-miss-twice", ordinal: 3, name: None, at: 10 }).await?;
    let resolved_child = crate::test_store::projection_resource(&reopened, &key()?)
        .await?
        .ok_or("surviving parent's child deleted")?;
    assert_eq!(resolved_child.name.as_deref(), Some("parent-one"));
    assert_eq!(
        field(&state(&resolved_pool, &catalog).await?.0, 3)?,
        Some(Value::Text("parent-one".to_owned()))
    );
    parent_detail(&reopened, &ParentDetailFixture { catalog: &catalog, parent: &one, sweep: "one-miss-once", ordinal: 4, name: None, at: 12 }).await?;
    parent_detail(&reopened, &ParentDetailFixture { catalog: &catalog, parent: &one, sweep: "one-miss-twice", ordinal: 5, name: None, at: 14 }).await?;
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
            .fetch_one(&resolved_pool)
            .await?,
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM resource_scopes WHERE id=$1 AND missing_complete<2"
        )
        .bind(PORTAL)
        .fetch_one(&resolved_pool)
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
    let resolved_projection = crate::test_store::projection_resource(&reopened, &key()?)
        .await?
        .ok_or("detached root-owned child deleted")?;
    assert_eq!(first_seen(&resolved_pool).await?, original_seen);
    assert_eq!(resolved_projection.name.as_deref(), Some("root"));
    assert_eq!(
        crate::test_store::projection_resources(&reopened, None, 100)
            .await?
            .len(),
        1
    );
    reopened.close().await;
    resolved_pool.close().await;
    database.finish().await?;
    Ok(())
}
