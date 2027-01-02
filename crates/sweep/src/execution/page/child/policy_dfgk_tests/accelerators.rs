use super::*;

const FAMILIES: &[(&str, &str, &str, &str)] = &[
    (
        "standard",
        "AWS::GlobalAccelerator::Accelerator",
        "AWS::GlobalAccelerator::Listener",
        "AWS::GlobalAccelerator::EndpointGroup",
    ),
    (
        "custom",
        "AWS::ApiOnly::GlobalAcceleratorCustomRoutingAccelerator",
        "AWS::ApiOnly::GlobalAcceleratorCustomRoutingListener",
        "AWS::ApiOnly::GlobalAcceleratorCustomRoutingEndpointGroup",
    ),
];

#[tokio::test]
async fn given_standard_and_custom_accelerators_when_bound_child_pages_resume_then_global_nodes_and_parent_edges_survive_reopen()
-> TestResult {
    let catalog = fixture::catalog()?;
    let scenario = Scenario::new(&catalog, "accelerator-routing-family-descendants").await?;
    for operation in ["ListAccelerators", "ListCustomRoutingAccelerators"] {
        scenario
            .seed(fixture::plan(&catalog, "global-accelerator", operation)?)
            .await?;
    }
    let mut requests = BTreeSet::new();
    for _ in 0..32 {
        let lease = scenario
            .store
            .claim(&scenario.sweep, 1001, 10_000)
            .await?
            .ok_or("accelerator child page was lost")?;
        let operation = lease.scope().operation().as_str().to_owned();
        let plan = fixture::plan(&catalog, "global-accelerator", &operation)?;
        let (request, wire) = scenario.request(plan, &lease).await?;
        let second_page = lease.token().is_some();
        assert_descendant(&operation, &wire, &lease, second_page, &mut requests)?;
        let body = response(&operation, &wire, second_page)?;
        scenario
            .apply(&catalog, plan, lease, &request, body)
            .await?;
    }
    assert_eq!(requests.len(), 24);
    assert!(
        scenario
            .store
            .claim(&scenario.sweep, 1001, 10_000)
            .await?
            .is_none()
    );
    let Scenario {
        database,
        store,
        sweep,
        ..
    } = scenario;
    drop(store);
    let reopened = crate::test_store::open_with_catalog(&database, catalog.raw_bytes()).await?;
    assert!(reopened.claim(&sweep, 2000, 10_000).await?.is_none());
    let reader = crate::test_store::reader(&database).await?;
    assert_persisted(&reader).await?;
    drop(reopened);
    drop(reader);
    drop(database);
    Ok(())
}

fn assert_descendant(
    operation: &str,
    wire: &Json,
    lease: &WorkLease,
    second_page: bool,
    requests: &mut BTreeSet<(String, String, bool)>,
) -> TestResult {
    if !operation.ends_with("Listeners") && !operation.ends_with("EndpointGroups") {
        return Ok(());
    }
    assert_eq!(
        wire.get("NextToken").and_then(Json::as_str),
        second_page.then_some("same-next-token")
    );
    let parent = lease
        .scope()
        .parent()
        .ok_or("accelerator descendant lost parent")?;
    let field = descendant_field(operation);
    assert_eq!(text(wire, field)?, parent.id.as_str());
    assert!(requests.insert((
        operation.to_owned(),
        parent.id.as_str().to_owned(),
        second_page
    )));
    Ok(())
}

fn descendant_field(operation: &str) -> &'static str {
    if operation.ends_with("Listeners") {
        "AcceleratorArn"
    } else {
        "ListenerArn"
    }
}

fn response(operation: &str, wire: &Json, second: bool) -> TestResult<Json> {
    match operation {
        "ListAccelerators" | "ListCustomRoutingAccelerators" => {
            let family = if operation == "ListAccelerators" {
                "standard"
            } else {
                "custom"
            };
            Ok(
                json!({"Accelerators":[{"AcceleratorArn":accelerator(family, "a")},
                {"AcceleratorArn":accelerator(family, "b")}]}),
            )
        }
        "DescribeAccelerator" => {
            Ok(json!({"Accelerator":{"AcceleratorArn":text(wire, "AcceleratorArn")?}}))
        }
        "ListTagsForResource" => Ok(json!({"Tags":[]})),
        "ListListeners" | "ListCustomRoutingListeners" => {
            let arn = format!(
                "{}/listener/{}",
                text(wire, "AcceleratorArn")?,
                page(second)
            );
            paginated(json!({"Listeners":[{"ListenerArn":arn}]}), second)
        }
        "ListEndpointGroups" | "ListCustomRoutingEndpointGroups" => {
            let arn = format!(
                "{}/endpoint-group/{}",
                text(wire, "ListenerArn")?,
                page(second)
            );
            paginated(
                json!({"EndpointGroups":[{"EndpointGroupArn":arn,"EndpointGroupRegion":"eu-west-1"}]}),
                second,
            )
        }
        _ => Err(format!("unexpected accelerator work: {operation}").into()),
    }
}

fn paginated(mut response: Json, second: bool) -> TestResult<Json> {
    if !second {
        response
            .as_object_mut()
            .ok_or("response is not an object")?
            .insert("NextToken".to_owned(), json!("same-next-token"));
    }
    Ok(response)
}

fn page(second: bool) -> &'static str {
    if second { "second" } else { "first" }
}
fn accelerator(family: &str, name: &str) -> String {
    format!("arn:aws:globalaccelerator::123456789012:accelerator/{family}-{name}")
}

type StoredEdge = (String, String, String, String, String);

async fn assert_persisted(reader: &sqlx::PgPool) -> TestResult {
    let mut expected_nodes = BTreeSet::new();
    let mut expected_edges = BTreeSet::new();
    for (family, accelerator_kind, listener_kind, group_kind) in FAMILIES {
        for name in ["a", "b"] {
            insert_accelerator_expected(
                &mut expected_nodes,
                &mut expected_edges,
                family,
                name,
                accelerator_kind,
                listener_kind,
                group_kind,
            );
        }
    }
    let nodes: Vec<(String, String)> =
        sqlx::query_as("SELECT kind,id FROM inventory.resources ORDER BY kind,id")
            .fetch_all(reader)
            .await?;
    let edges: Vec<StoredEdge> = sqlx::query_as("SELECT from_kind,from_id,to_kind,to_id,relation FROM inventory.edges ORDER BY from_kind,from_id,to_kind,to_id,relation").fetch_all(reader).await?;
    assert_eq!(nodes.into_iter().collect::<BTreeSet<_>>(), expected_nodes);
    assert_eq!(edges.into_iter().collect::<BTreeSet<_>>(), expected_edges);
    let regions: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT region FROM inventory.resources")
            .fetch_all(reader)
            .await?;
    assert_eq!(regions, vec![Region::Global.as_str().to_owned()]);
    Ok(())
}

fn insert_accelerator_expected(
    expected_nodes: &mut BTreeSet<(String, String)>,
    expected_edges: &mut BTreeSet<StoredEdge>,
    family: &str,
    name: &str,
    accelerator_kind: &str,
    listener_kind: &str,
    group_kind: &str,
) {
    let accelerator = accelerator(family, name);
    expected_nodes.insert((accelerator_kind.to_owned(), accelerator.clone()));
    for listener_page in ["first", "second"] {
        let listener = format!("{accelerator}/listener/{listener_page}");
        expected_nodes.insert((listener_kind.to_owned(), listener.clone()));
        expected_edges.insert((
            listener_kind.to_owned(),
            listener.clone(),
            accelerator_kind.to_owned(),
            accelerator.clone(),
            "IN_ACCELERATOR".to_owned(),
        ));
        insert_group_pages(
            expected_nodes,
            expected_edges,
            listener_kind,
            group_kind,
            &listener,
        );
    }
}

fn insert_group_pages(
    expected_nodes: &mut BTreeSet<(String, String)>,
    expected_edges: &mut BTreeSet<StoredEdge>,
    listener_kind: &str,
    group_kind: &str,
    listener: &str,
) {
    for group_page in ["first", "second"] {
        let group = format!("{listener}/endpoint-group/{group_page}");
        expected_nodes.insert((group_kind.to_owned(), group.clone()));
        expected_edges.insert((
            group_kind.to_owned(),
            group,
            listener_kind.to_owned(),
            listener.to_owned(),
            "IN_LISTENER".to_owned(),
        ));
    }
}
