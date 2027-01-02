use super::*;
mod definitions;
use definitions::{cases, child_row};
use inventory_core::catalog::runtime::CallablePlan;

struct Case {
    service: &'static str,
    version: &'static str,
    root: &'static str,
    child: &'static str,
    root_kind: &'static str,
    kind: &'static str,
    roots: Json,
    parents: [&'static str; 2],
    items: &'static str,
    identity: &'static str,
    relation: &'static str,
    paginated: bool,
}

#[tokio::test]
async fn given_two_owned_parents_when_native_child_pages_resume_then_every_child_and_exact_parent_edge_persists()
-> TestResult {
    for case in cases() {
        let bytes = compiled(
            case.service,
            case.version,
            &[case.root, case.child],
            case.root_kind,
        )?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let scenario = Scenario::new(&catalog, case.child).await?;
        scenario
            .seed(plan(&catalog, case.service, case.root)?)
            .await?;
        let root_lease = scenario.claim().await?;
        assert_eq!(root_lease.scope().operation().as_str(), case.root);
        let root = plan(&catalog, case.service, case.root)?;
        let child = plan(&catalog, case.service, case.child)?;
        let (request, wire) = scenario.request(root, &root_lease).await?;
        if case.service == "medialive" {
            assert_index_link(&catalog, root, child, root_lease.scope().branch())?;
            assert_source_fields(&case.roots, &request, root, child, root_lease.scope())?;
        }
        if case.child == "ListWorkflowVersions" {
            assert!(native_input(&wire)?.contains("type=PRIVATE"));
        }
        scenario
            .apply(&catalog, root, root_lease, &request, case.roots.clone())
            .await?;
        let expected = child_pages(&case, &scenario, &catalog, child).await?;
        assert_eq!(
            scenario.stored(case.kind).await?,
            expected,
            "{}",
            case.child
        );
    }
    Ok(())
}

fn source_binding_path<'a>(
    root: &CallablePlan<'_>,
    child: &'a CallablePlan<'_>,
) -> TestResult<&'a [inventory_core::record::FieldId]> {
    let source_path = child
        .bindings()
        .iter()
        .find_map(|binding| match &binding.source {
            inventory_core::catalog::runtime::BindingSource::Operation {
                service,
                operation,
                path,
            } if service.as_ref() == root.service_name()
                && operation.as_ref() == root.operation_name() =>
            {
                Some(path.as_ref())
            }
            _ => None,
        })
        .ok_or("child has no matching operation source binding")?;
    Ok(source_path)
}

fn assert_source_value(
    current_projected: &dyn inventory_core::record::RecordRead,
    source_path: &[inventory_core::record::FieldId],
) -> TestResult {
    let (_, value) =
        crate::execution::page::child::binding::row_value(current_projected, source_path)?;
    assert!(
        matches!(
            &value,
            Some(inventory_core::record::Value::Text(text)) if !text.is_empty()
        ),
        "root item omitted or emptied child source binding: {value:?}"
    );
    Ok(())
}

fn assert_source_fields(
    response: &Json,
    request: &inventory_core::record::Record,
    root: &CallablePlan<'_>,
    child: &CallablePlan<'_>,
    scope: &inventory_core::inventory::ScopeKey,
) -> TestResult {
    let parent_branch = scope.branch();
    let fields = crate::sdk_test_support::production_fields()?;
    let resolved_response = crate::sdk_test_support::record_from_json(&fields, response)?;
    let source_path = source_binding_path(root, child)?;
    let items =
        crate::execution::page::child::record::item_records(&resolved_response, root.items())?;
    assert_eq!(items.len(), 2, "root item plan {:?}", root.items());
    let parent_execution_branch = parent_branch.and_then(|discriminator| {
        root.branches()
            .iter()
            .find(|branch| branch.discriminator.as_str() == discriminator)
    });
    assert!(
        !matches!(
            root.effective_emission(parent_execution_branch),
            inventory_core::catalog::runtime::Emission::DiscoveryOnly
        ),
        "root emits discovery only"
    );
    let projected = items
        .iter()
        .map(|item| crate::resource_projection::project(root, item))
        .collect::<Result<Vec<_>, _>>()?;
    let ancestries = crate::execution::page::child::contexts::contexts(
        &projected,
        &crate::execution::page::child::PageSources::new(
            root,
            request,
            &resolved_response,
            &inventory_core::inventory::DiscoveryContext::empty(),
            scope,
        ),
    )?;
    assert_eq!(ancestries.len(), 2);
    for ((item, current_projected), ancestry) in items.iter().zip(&projected).zip(&ancestries) {
        assert!(
            crate::row_policy::selected(
                root,
                parent_execution_branch,
                item,
                request,
                &resolved_response
            )?,
            "root item rejected by row policy"
        );
        assert!(
            crate::row_policy::child(
                child,
                None,
                root,
                current_projected,
                ancestry,
                parent_branch
            )?,
            "child row policy rejected root item"
        );
        assert_source_value(current_projected, source_path)?;
    }
    Ok(())
}
fn assert_index_link(
    catalog: &RuntimeCatalog<'_>,
    root: &CallablePlan<'_>,
    child: &CallablePlan<'_>,
    parent_branch: Option<&str>,
) -> TestResult {
    let index = inventory_core::catalog::runtime::ExecutionIndex::build(catalog)?;
    let is_consumer = index
        .candidates_for_branch(root.service_name(), root.operation_name(), parent_branch)
        .any(|candidate| candidate.operation_name() == child.operation_name());
    assert!(is_consumer, "child is absent from parent consumer index");
    let producer = index
        .stage_id(root.service_name(), root.operation_name(), parent_branch)
        .ok_or("root stage absent from execution index")?;
    let linked = index
        .consumers(producer)
        .filter_map(|id| index.plan(id))
        .any(|candidate| candidate.operation_name() == child.operation_name());
    assert!(linked, "child absent from producer stage consumers");
    Ok(())
}

type ExpectedGraph = (BTreeSet<String>, BTreeSet<super::fixture::Edge>);

async fn child_pages(
    case: &Case,
    scenario: &Scenario<'_, '_>,
    catalog: &RuntimeCatalog<'_>,
    child: &CallablePlan<'_>,
) -> TestResult<ExpectedGraph> {
    let mut expected = ExpectedGraph::default();
    let mut seen = BTreeSet::new();
    for _ in 0..if case.paginated { 4 } else { 2 } {
        let lease = scenario.claim().await.map_err(|error| {
            format!(
                "{}: {error}; purpose={:?}; branches={}; bindings={:?}",
                case.child,
                child.purpose(),
                child.branches().len(),
                child.bindings()
            )
        })?;
        assert_eq!(lease.scope().operation().as_str(), case.child);
        let second = lease.token().is_some();
        let parent_key = lease
            .scope()
            .parent()
            .ok_or("child lost discovered owner")?;
        let owner = parent_key.id.as_str();
        let (request, wire) = scenario.request(child, &lease).await?;
        let parent = bound(child, &request)?;
        assert!(case.parents.contains(&parent.as_str()));
        assert_parent(&wire, &parent)?;
        assert_cursor(&wire, second)?;
        assert!(seen.insert((parent.clone(), second)));
        let rows = if case.paginated {
            vec![child_row(case, &parent, second)?]
        } else {
            vec![
                child_row(case, &parent, false)?,
                child_row(case, &parent, true)?,
            ]
        };
        expect_child_rows(case, &rows, &parent, owner, &mut expected)?;
        let body = json!({(case.items):rows});
        let inner_body = if case.paginated {
            let token_id = child
                .pagination()
                .tokens
                .first()
                .and_then(|binding| binding.response_path.last())
                .copied()
                .ok_or("paginated child has no output token member")?;
            page(body, catalog.catalog().field_name(token_id)?, second)?
        } else {
            body
        };
        scenario
            .apply(catalog, child, lease, &request, inner_body)
            .await?;
    }
    assert_eq!(
        seen.len(),
        if case.paginated { 4 } else { 2 },
        "{}",
        case.child
    );
    Ok(expected)
}

fn expect_child_rows(
    case: &Case,
    rows: &[Json],
    parent: &str,
    owner: &str,
    expected: &mut ExpectedGraph,
) -> TestResult {
    for row in rows {
        let value = row
            .get(case.identity)
            .and_then(Json::as_str)
            .ok_or("fixture native child identity absent")?;
        let id = if matches!(
            case.child,
            "ListBotAliases"
                | "ListBotVersions"
                | "ListPrivateGraphEndpoints"
                | "ListServicePrincipalNames"
        ) {
            format!("{}:{}|{}:{}", parent.len(), parent, value.len(), value)
        } else {
            value.to_owned()
        };
        assert!(
            expected.0.insert(id.clone()),
            "different pages must retain distinct identities: {id}"
        );
        expected
            .1
            .insert((id, owner.to_owned(), case.relation.to_owned()));
    }
    Ok(())
}

struct TemplateAclPage<'a> {
    expected: &'a mut BTreeSet<String>,
    edges: &'a mut BTreeSet<(String, String, String)>,
}

fn template_acl_body(
    operation: &str,
    plan: &CallablePlan<'_>,
    request: &inventory_core::record::Record,
    wire: &http::Request<bytes::Bytes>,
    second: bool,
    expected: &mut TemplateAclPage<'_>,
) -> TestResult<Json> {
    match operation {
        "ListConnectors" => Ok(
            json!({"Connectors":[{"Arn":"arn:aws:pca-connector-ad:us-east-1:123456789012:connector/11111111-1111-1111-1111-111111111111"}]}),
        ),
        "ListTemplates" => {
            let parent = bound(plan, request)?;
            assert_parent(wire, &parent)?;
            page(
                json!({"Templates":[{"Arn":format!("{parent}/template/{}", if second { "22222222-2222-2222-2222-222222222222" } else { "11111111-1111-1111-1111-111111111111" })}]}),
                "NextToken",
                second,
            )
        }
        "ListTemplateGroupAccessControlEntries" => {
            let parent = bound(plan, request)?;
            assert_parent(wire, &parent)?;
            let sid = if second { "S-1-5-21-2" } else { "S-1-5-21-1" };
            let id = format!("{}:{}|{}:{}", parent.len(), parent, sid.len(), sid);
            expected.expected.insert(id.clone());
            expected
                .edges
                .insert((id, parent.clone(), "IN_TEMPLATE".to_owned()));
            page(
                json!({"AccessControlEntries":[{"GroupSecurityIdentifier":sid}]}),
                "NextToken",
                second,
            )
        }
        _ => Err("unexpected content or write operation scheduled".into()),
    }
}

#[tokio::test]
async fn given_pca_templates_with_shared_group_sid_when_nested_acl_pages_resume_then_template_scoped_entries_do_not_collapse()
-> TestResult {
    let bytes = compiled(
        "pca-connector-ad",
        "2018-05-10",
        &[
            "ListConnectors",
            "ListTemplates",
            "ListTemplateGroupAccessControlEntries",
        ],
        "AWS::PCAConnectorAD::Connector",
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let scenario = Scenario::new(&catalog, "pca-template-acl").await?;
    scenario
        .seed(plan(&catalog, "pca-connector-ad", "ListConnectors")?)
        .await?;
    let mut expected = BTreeSet::new();
    let mut edges = BTreeSet::new();
    for _ in 0..7 {
        let lease = scenario.claim().await?;
        let operation = lease.scope().operation().as_str().to_owned();
        let plan = plan(&catalog, "pca-connector-ad", &operation)?;
        let (request, wire) = scenario.request(plan, &lease).await?;
        let second = lease.token().is_some();
        assert_cursor(&wire, second)?;
        let mut page_state = TemplateAclPage {
            expected: &mut expected,
            edges: &mut edges,
        };
        let body = template_acl_body(&operation, plan, &request, &wire, second, &mut page_state)?;
        scenario
            .apply(&catalog, plan, lease, &request, body)
            .await?;
    }
    assert_eq!(expected.len(), 4);
    assert_eq!(
        scenario
            .stored("AWS::PCAConnectorAD::TemplateGroupAccessControlEntry")
            .await?,
        (expected, edges)
    );
    Ok(())
}
