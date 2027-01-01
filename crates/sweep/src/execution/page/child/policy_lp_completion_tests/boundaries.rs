use super::*;
use inventory_core::catalog::runtime::CallablePlan;
mod empty_parent;

type RejectedCase = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    Json,
    Option<(&'static str, Json)>,
    &'static str,
    &'static str,
    &'static str,
);

fn rejected_cases() -> Vec<RejectedCase> {
    vec![
        (
            "lex-models-v2",
            "2020-08-07",
            "ListBots",
            "ListBotAliases",
            "AWS::Lex::Bot",
            "AWS::Lex::BotAlias",
            json!({"botSummaries":[{"botId":"BOT0000001"}]}),
            None,
            "botAliasSummaries",
            "botAliasId",
            "ALIAS00001",
        ),
        (
            "lex-models-v2",
            "2020-08-07",
            "ListBots",
            "ListBotVersions",
            "AWS::Lex::Bot",
            "AWS::Lex::BotVersion",
            json!({"botSummaries":[{"botId":"BOT0000001"}]}),
            None,
            "botVersionSummaries",
            "botVersion",
            "1",
        ),
        (
            "neptune-graph",
            "2023-11-29",
            "ListGraphs",
            "ListPrivateGraphEndpoints",
            "AWS::NeptuneGraph::Graph",
            "AWS::NeptuneGraph::PrivateGraphEndpoint",
            json!({"graphs":[{"arn":"arn:aws:neptune-graph:us-east-1:123456789012:graph/g-1234567890","id":"g-1234567890"}]}),
            None,
            "privateGraphEndpoints",
            "vpcId",
            "vpc-11111111",
        ),
        (
            "pca-connector-ad",
            "2018-05-10",
            "ListConnectors",
            "ListTemplateGroupAccessControlEntries",
            "AWS::PCAConnectorAD::Connector",
            "AWS::PCAConnectorAD::TemplateGroupAccessControlEntry",
            json!({"Connectors":[{"Arn":"arn:aws:pca-connector-ad:us-east-1:123456789012:connector/11111111-1111-1111-1111-111111111111"}]}),
            Some((
                "ListTemplates",
                json!({"Templates":[{"Arn":"arn:aws:pca-connector-ad:us-east-1:123456789012:connector/11111111-1111-1111-1111-111111111111/template/22222222-2222-2222-2222-222222222222"}]}),
            )),
            "AccessControlEntries",
            "GroupSecurityIdentifier",
            "S-1-5-21-1",
        ),
    ]
}

#[tokio::test]
async fn given_a_persisted_child_page_when_a_mixed_native_continuation_is_rejected_then_prior_rows_references_edges_and_cursor_survive_reopen()
-> TestResult {
    for (
        service,
        version,
        root,
        child,
        root_kind,
        child_kind,
        roots,
        middle,
        items,
        field,
        valid,
    ) in rejected_cases()
    {
        let mut operations = vec![root];
        if let Some((operation, _)) = &middle {
            operations.push(operation);
        }
        operations.push(child);
        let bytes = compiled(service, version, &operations, root_kind)?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let scenario = Scenario::new(&catalog, child).await?;
        scenario.seed(plan(&catalog, service, root)?).await?;
        let lease = scenario.claim().await?;
        let callable = plan(&catalog, service, root)?;
        let (request, _) = scenario.request(callable, &lease).await?;
        scenario
            .apply(&catalog, callable, lease, &request, roots)
            .await?;
        if let Some((operation, response)) = middle {
            let resolved_lease = scenario.claim().await?;
            assert_eq!(resolved_lease.scope().operation().as_str(), operation);
            let resolved_callable = plan(&catalog, service, operation)?;
            let (resolved_request, _) =
                scenario.request(resolved_callable, &resolved_lease).await?;
            scenario
                .apply(
                    &catalog,
                    resolved_callable,
                    resolved_lease,
                    &resolved_request,
                    response,
                )
                .await?;
        }
        let inner_scenario = reject_continuation(
            scenario,
            &catalog,
            plan(&catalog, service, child)?,
            &ContinuationFixture {
                child_kind,
                items,
                field,
                valid,
            },
        )
        .await?;
        assert_eq!(inner_scenario.stored(root_kind).await?.0.len(), 1);
    }
    Ok(())
}

struct ContinuationFixture<'a> {
    child_kind: &'a str,
    items: &'a str,
    field: &'a str,
    valid: &'a str,
}

async fn persist_first_page<'a, 'catalog>(
    scenario: &Scenario<'a, 'catalog>,
    catalog: &'a RuntimeCatalog<'catalog>,
    callable: &CallablePlan<'catalog>,
    fixture: &ContinuationFixture<'_>,
) -> TestResult<(&'static str, String)> {
    let lease = scenario.claim().await?;
    assert_eq!(
        lease.scope().operation().as_str(),
        callable.operation_name()
    );
    assert!(lease.token().is_none());
    let (request, wire) = scenario.request(callable, &lease).await?;
    assert_parent(&wire, &bound(callable, &request)?)?;
    let token_field = if callable.service_name() == "pca-connector-ad" {
        "NextToken"
    } else {
        "nextToken"
    };
    let token = format!("resume-{}", callable.operation_name());
    scenario
        .apply(
            catalog,
            callable,
            lease,
            &request,
            json!({(fixture.items):[row(fixture.field, fixture.valid)],(token_field):token}),
        )
        .await?;
    Ok((token_field, token))
}

fn rejected_response(items: &str, field: &str, token_field: &str) -> TestResult<Json> {
    let fresh = match field {
        "botAliasId" => "ALIAS00002",
        "botVersion" => "2",
        "vpcId" => "vpc-22222222",
        "GroupSecurityIdentifier" => "S-1-5-21-2",
        _ => return Err("unexpected rejected identity fixture".into()),
    };
    let response =
        json!({(items):[row(field, fresh),row(field, "")],(token_field):"must-not-commit"});
    Ok(response)
}

async fn reject_continuation<'a, 'catalog>(
    scenario: Scenario<'a, 'catalog>,
    catalog: &'a RuntimeCatalog<'catalog>,
    callable: &CallablePlan<'catalog>,
    fixture: &ContinuationFixture<'_>,
) -> TestResult<Scenario<'a, 'catalog>> {
    let (token_field, token) = persist_first_page(&scenario, catalog, callable, fixture).await?;
    let child_kind = fixture.child_kind;
    let resolved_scenario = scenario.reopen(catalog).await?;
    let resolved_lease = resolved_scenario.claim().await?;
    let checkpoint = resolved_lease
        .token()
        .ok_or("successful first page lost its continuation")?
        .to_vec();
    let before = boundary_snapshot(&resolved_scenario).await?;
    let saved = resolved_scenario.stored(child_kind).await?;
    assert_eq!(saved.0.len(), 1);
    assert_eq!(saved.1.len(), 1);
    let (resolved_request, resolved_wire) =
        resolved_scenario.request(callable, &resolved_lease).await?;
    assert_boundary_cursor(&resolved_wire, token_field, &token)?;
    let response = rejected_response(fixture.items, fixture.field, token_field)?;
    let error = resolved_scenario
        .apply(
            catalog,
            callable,
            resolved_lease.clone(),
            &resolved_request,
            response,
        )
        .await
        .err()
        .ok_or("empty correlated continuation was committed")?;
    assert!(
        error
            .to_string()
            .contains("modeled identity text operand is empty"),
        "{error}"
    );
    let resolved_scenario_2 = resolved_scenario.reopen(catalog).await?;
    assert_eq!(boundary_snapshot(&resolved_scenario_2).await?, before);
    assert_eq!(resolved_scenario_2.stored(child_kind).await?, saved);
    resolved_scenario_2
        .store
        .release_lease(resolved_lease)
        .await?;
    let retry = resolved_scenario_2.claim().await?;
    assert_eq!(
        retry.scope().operation().as_str(),
        callable.operation_name()
    );
    assert_eq!(retry.token(), Some(checkpoint.as_slice()));
    let (_, retry_wire) = resolved_scenario_2.request(callable, &retry).await?;
    assert_boundary_cursor(&retry_wire, token_field, &token)?;
    Ok(resolved_scenario_2)
}

fn assert_boundary_cursor(
    wire: &http::Request<bytes::Bytes>,
    field: &str,
    expected: &str,
) -> TestResult {
    let query = wire.uri().query().and_then(|query| {
        query
            .split('&')
            .filter_map(|part| part.split_once('='))
            .find_map(|(key, value)| key.eq_ignore_ascii_case(field).then_some(value))
    });
    let body = if wire.body().is_empty() {
        None
    } else {
        serde_json::from_slice::<Json>(wire.body())?
            .get(field)
            .and_then(Json::as_str)
            .map(str::to_owned)
    };
    assert_eq!(query.or(body.as_deref()), Some(expected));
    Ok(())
}

async fn boundary_snapshot(scenario: &Scenario<'_, '_>) -> TestResult<Vec<Vec<String>>> {
    let reader = crate::test_store::reader(&scenario.database).await?;
    let mut tables = Vec::new();
    for query in [
        "SELECT row_to_json(t)::text FROM (SELECT sweep_id,scope_key,state,generation,lease_until,token,bindings,context FROM inventory.work_queue ORDER BY sweep_id,scope_key) t",
        "SELECT row_to_json(t)::text FROM (SELECT account,region,kind,id,name,content_hash,first_seen,last_changed FROM inventory.resources ORDER BY account,region,kind,id) t",
        "SELECT row_to_json(t)::text FROM (SELECT kind,id,record FROM inventory.resource_facets ORDER BY kind,id,record) t",
        "SELECT row_to_json(t)::text FROM (SELECT from_account,from_region,from_kind,from_id,target_scope,target_kind,target_path,target_value,relation,source,resolution FROM inventory.unresolved_refs ORDER BY from_account,from_region,from_kind,from_id,target_scope,target_kind,target_path,target_value,relation,source) t",
        "SELECT row_to_json(t)::text FROM (SELECT from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source FROM inventory.edges ORDER BY from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source) t",
    ] {
        tables.push(
            sqlx::query_scalar::<_, String>(query)
                .fetch_all(&reader)
                .await?,
        );
    }
    Ok(tables)
}

fn row(field: &str, value: &str) -> Json {
    if field == "vpcId" {
        json!({"vpcId":value,"subnetIds":["subnet-11111111"],"status":"AVAILABLE"})
    } else {
        json!({(field):value})
    }
}
