use inventory_core::record::{Key, Record};

use super::*;
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_native_list_detail_and_metadata_when_sparse_list_repeats_then_canonical_state_and_edges_survive()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    full(&store, &catalog, false).await?;
    let before = state(&pool, &catalog).await?;
    persist(
        &store,
        &catalog,
        "ListPortals",
        json!({"portals":[{"portalArn":PORTAL}]}),
        10,
    )
    .await?;
    assert_eq!(state(&pool, &catalog).await?, before);
    assert_eq!(
        crate::test_store::projection_resource(&store, &key()?)
            .await?
            .ok_or("portal absent")?
            .name
            .as_deref(),
        Some("detail-name")
    );
    assert_eq!(field(&before.0, 2)?, Some(Value::Text(BROWSER.to_owned())));
    assert_eq!(
        field(&before.0, 7)?,
        Some(Value::Text("<metadata/>".to_owned()))
    );
    let edges = crate::test_store::projection_edges_for(&store, &key()?, None, 100).await?;
    assert_eq!(edges.edges.len(), 1);
    assert_eq!(
        edges
            .edges
            .first()
            .ok_or("settings edge absent")?
            .to
            .id
            .as_str(),
        BROWSER
    );
    store.close().await;
    pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_identical_native_facets_when_completion_order_reverses_then_final_bytes_hash_name_and_edges_match()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (left_db, left, left_pool) = store_with_reader(&catalog).await?;
    let (right_db, right, right_pool) = store_with_reader(&catalog).await?;
    full(&left, &catalog, false).await?;
    full(&right, &catalog, true).await?;
    let left_state = state(&left_pool, &catalog).await?;
    let right_state = state(&right_pool, &catalog).await?;
    assert_eq!(left_state.0, right_state.0);
    assert_eq!(left_state.2, right_state.2);
    assert_eq!(
        crate::test_store::projection_resource(&left, &key()?).await?,
        crate::test_store::projection_resource(&right, &key()?).await?
    );
    assert_eq!(
        crate::test_store::projection_edges_for(&left, &key()?, None, 100)
            .await?
            .edges,
        crate::test_store::projection_edges_for(&right, &key()?, None, 100)
            .await?
            .edges
    );
    left.close().await;
    right.close().await;
    left_pool.close().await;
    right_pool.close().await;
    left_db.finish().await?;
    right_db.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_previous_detail_fields_when_that_source_omits_them_then_only_owned_values_and_edges_are_removed()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    full(&store, &catalog, false).await?;
    persist(
        &store,
        &catalog,
        "GetPortal",
        json!({"portal":{"portalArn":PORTAL}}),
        10,
    )
    .await?;
    let cleared = state(&pool, &catalog).await?;
    assert_eq!(field(&cleared.0, 2)?, None);
    assert_eq!(field(&cleared.0, 3)?, None);
    assert_eq!(
        field(&cleared.0, 7)?,
        Some(Value::Text("<metadata/>".to_owned()))
    );
    assert_eq!(
        crate::test_store::projection_resource(&store, &key()?)
            .await?
            .ok_or("portal absent")?
            .name,
        None
    );
    assert_eq!(
        crate::test_store::projection_edges_for(&store, &key()?, None, 100)
            .await?
            .edges,
        Vec::new()
    );
    persist(
        &store,
        &catalog,
        "GetPortalServiceProviderMetadata",
        json!({"portalArn":PORTAL}),
        11,
    )
    .await?;
    assert_eq!(field(&state(&pool, &catalog).await?.0, 7)?, None);
    store.close().await;
    pool.close().await;
    database.finish().await?;
    Ok(())
}

#[test]
fn given_named_kind_when_owned_row_is_assembled_then_nonempty_name_matches_legacy() -> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup("workspaces-web", "ListPortals")
        .ok_or("portal plan absent")?;
    let kind = plan.kind();
    let name_path = catalog.name_path(kind).ok_or("portal name path absent")?;
    assert_eq!(name_path.path.len(), 1);
    let name_field = name_path.path.first().ok_or("name field absent")?;
    assert_eq!(catalog.catalog().field_name(*name_field)?, "displayName");
    let rows = named_portal_rows(plan)?;
    assert_eq!(rows.len(), 1);
    let row = rows.first().ok_or("portal row absent")?;
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let identity = || record::IdentityContext {
        account: &account,
        region: &home,
    };
    let region = Region::Regional(home.clone());
    let request = Record::encode(&Value::Map(BTreeMap::new()))?;
    let context = DiscoveryContext::empty();
    let legacy = observation(
        IdentityScope {
            catalog: &catalog,
            identity_context: identity(),
            plan,
            region: &region,
            request: &request,
        },
        row.clone(),
        &context,
    )?;
    assert_eq!(legacy.name(), Some("owned portal"));
    let prepared = identities(
        IdentityScope {
            catalog: &catalog,
            identity_context: identity(),
            plan,
            region: &region,
            request: &request,
        },
        &rows,
        &[context],
    )?;
    let moved = observations(
        rows,
        prepared,
        plan.hash_exclusions(),
        plan.facet_precedence(),
    )?;
    let actual = moved.first().ok_or("owned observation absent")?;
    assert_eq!(actual.name(), Some("owned portal"));
    assert_eq!(actual.name(), legacy.name());
    Ok(())
}

fn named_portal_rows(plan: &CallablePlan<'_>) -> TestResult<Vec<Record>> {
    let fields = catalog_tool::smithy::Registry::parse(fixture::FIELDS)?;
    let portal = Value::Map(BTreeMap::from([
        (
            fixture_key(&fields, "portalArn")?,
            Value::Text(PORTAL.to_owned()),
        ),
        (
            fixture_key(&fields, "displayName")?,
            Value::Text("owned portal".to_owned()),
        ),
    ]));
    let response = Record::encode(&Value::Map(BTreeMap::from([(
        fixture_key(&fields, "portals")?,
        Value::List(vec![portal]),
    )])))?;
    Ok(record::item_records(&response, plan.items())?)
}

fn fixture_key(fields: &catalog_tool::smithy::Registry, name: &str) -> TestResult<Key> {
    fields
        .id(name)
        .map(Key::Field)
        .ok_or_else(|| format!("catalog field {name} absent").into())
}
