use super::*;
pub(in crate::execution::page::child::binding_tests) type Resource =
    (String, String, String, String);
pub(in crate::execution::page::child::binding_tests) type Edge = (Resource, String, Resource);
pub(in crate::execution::page::child::binding_tests) fn key(
    region: &str,
    kind: &str,
    id: &str,
) -> Resource {
    (
        "123456789012".to_owned(),
        region.to_owned(),
        kind.to_owned(),
        id.to_owned(),
    )
}
fn edge_key(value: &ResourceKey) -> Resource {
    (
        value.account.as_str().to_owned(),
        value.region.as_str().to_owned(),
        value.kind.as_str().to_owned(),
        value.id.as_str().to_owned(),
    )
}
pub(in crate::execution::page::child::binding_tests) async fn assert_state(
    database: &TestDatabase,
    catalog: &RuntimeCatalog<'_>,
    resources: &BTreeSet<Resource>,
    edges: &BTreeSet<Edge>,
) -> TestResult {
    let reader = crate::test_store::reader(database).await?;
    let saved: Vec<Resource> = sqlx::query_as(
        "SELECT account,region,kind,id FROM inventory.resources ORDER BY account,region,kind,id",
    )
    .fetch_all(&reader)
    .await?;
    assert_eq!(
        saved.into_iter().collect::<BTreeSet<_>>(),
        *resources,
        "canonical ResourceKeys differ"
    );
    reader.close().await;
    let store = crate::test_store::open_with_catalog(database, catalog.raw_bytes()).await?;
    let next_saved = crate::test_store::projection_edges(&store, None, 1000)
        .await?
        .edges
        .into_iter()
        .map(|edge| {
            (
                edge_key(&edge.from),
                edge.relation.as_str().to_owned(),
                edge_key(&edge.to),
            )
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(next_saved, *edges, "actual resolved graph edges differ");
    Ok(())
}

pub(in crate::execution::page::child::binding_tests) async fn unbranched_source(
    catalog: &RuntimeCatalog<'_>,
) -> TestResult {
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry).await?;
    let sweep = SweepId::new("unbranched-source-stage".to_owned())?;
    seed(&store, catalog, &sweep, false).await?;
    let lease = store
        .claim(&sweep, 1001, 10000)
        .await?
        .ok_or("producer stage absent")?;
    let producer = catalog
        .lookup("bindings", "ListParents0")
        .ok_or("producer plan absent")?;
    assert_eq!(lease.scope().branch(), Some("producer-stage"));
    let request = super::build_page_request(producer, &lease)?;
    apply(
        &store,
        catalog,
        producer,
        lease,
        &request,
        json!({"Items":[{"Id":"owner"}]}),
    )
    .await?;
    drop(store);
    let resolved_store = crate::test_store::open(&database).await?;
    let next_lease = resolved_store
        .claim(&sweep, 1001, 10000)
        .await?
        .ok_or("unbranched child absent")?;
    assert_eq!(next_lease.scope().operation().as_str(), "ListChildren");
    assert!(
        next_lease.scope().branch().is_none(),
        "producer stage masqueraded as target stage"
    );
    let ancestry = preparation::ancestry(next_lease.context(), next_lease.scope().context())?;
    let source_path = producer
        .context_projection()
        .selected
        .first()
        .ok_or("source projection absent")?;
    assert!(matches!(
        ancestry.value(&inventory_core::inventory::DiscoveryValueQuery {
            service: "bindings",
            operation: "ListParents0",
            branch: Some("producer-stage"),
            source: inventory_core::catalog::runtime::ContextSource::SelectedItem,
            path: source_path,
        })?,
        Some(ValueRef::Text("owner"))
    ));
    let child = catalog
        .lookup("bindings", "ListChildren")
        .ok_or("child plan absent")?;
    let resolved_request = super::build_page_request(child, &next_lease)?;
    let payload = super::request_payload(&resolved_request)?;
    assert_eq!(
        payload,
        json!({"OrganizationId":"org-0","EntityId":"owner","Regions":["us-west-2"]})
    );
    apply(
        &resolved_store,
        catalog,
        child,
        next_lease,
        &resolved_request,
        json!({"Items":[{"Id":"descendant"}]}),
    )
    .await?;
    drop(resolved_store);
    let parent = key("us-west-2", "AWS::ApiOnly::BindingParent", "owner");
    let next_child = key("us-west-2", "AWS::ApiOnly::BindingChild", "descendant");
    assert_state(
        &database,
        catalog,
        &BTreeSet::from([parent.clone(), next_child.clone()]),
        &BTreeSet::from([(next_child, "IN_PARENT".to_owned(), parent)]),
    )
    .await?;
    Ok(())
}
