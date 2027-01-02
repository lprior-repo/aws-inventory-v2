use super::*;
use std::collections::BTreeSet;

const WORKSPACES: [&str; 2] = ["factory-a", "factory-b"];
const IDS: [&str; 2] = [
    "66666666-6666-4666-8666-666666666666",
    "77777777-7777-4777-8777-777777777777",
];
const DATASET_IDS: [&str; 3] = [IDS[0], IDS[1], "88888888-8888-4888-8888-888888888888"];

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_both_dataset_sources_and_unattached_series_when_real_pages_resume_then_every_definition_is_queryable_without_execution_calls()
-> TestResult {
    let catalog = catalog()?;
    let mut scenario = Scenario::new(&catalog, "sitewise-definitions").await?;
    for operation in [
        "ListWorkspaces",
        "ListApplications",
        "ListDatasets",
        "ListTimeSeries",
    ] {
        scenario
            .seed(plan(&catalog, "iotsitewise", operation)?)
            .await?;
    }
    let mut requests = BTreeSet::new();
    for _ in 0..24 {
        let Some(lease) = scenario.store.claim(&scenario.sweep, 1001, 10_000).await? else {
            break;
        };
        consume_lease(&mut scenario, &catalog, lease, &mut requests).await?;
    }
    assert_eq!(requests.len(), 20);
    assert!(
        scenario
            .store
            .claim(&scenario.sweep, 1001, 10_000)
            .await?
            .is_none(),
    );
    let reader = scenario.reader().await?;
    let counts: Vec<(String, i64)> = sqlx::query_as(
        r#"SELECT kind,COUNT(*) FROM resource_facets GROUP BY kind ORDER BY kind COLLATE "C""#,
    )
    .fetch_all(&reader)
    .await?;
    assert_eq!(
        counts,
        vec![
            ("AWS::ApiOnly::IoTSiteWiseTimeSeries".to_owned(), 2),
            ("AWS::IoTSiteWise::Application".to_owned(), 2),
            ("AWS::IoTSiteWise::Dataset".to_owned(), 3),
            ("AWS::IoTSiteWise::Pipeline".to_owned(), 2),
            ("AWS::IoTSiteWise::Task".to_owned(), 2),
            ("AWS::IoTSiteWise::Workspace".to_owned(), 2)
        ]
    );
    let dataset_ids: Vec<String> = sqlx::query_scalar(
        r#"SELECT id FROM resource_facets WHERE kind='AWS::IoTSiteWise::Dataset' ORDER BY id COLLATE "C""#,
    )
    .fetch_all(&reader)
    .await?;
    assert_eq!(
        dataset_ids,
        DATASET_IDS
            .iter()
            .map(|id| arn("iotsitewise", &format!("dataset/{id}")))
            .collect::<Vec<_>>()
    );
    let edges = crate::test_store::projection_edges(&scenario.store, None, 30).await?;
    assert_eq!(edges.edges.len(), 6);
    for edge in edges.edges {
        assert_eq!(edge.relation.as_str(), "IN_WORKSPACE");
        assert_eq!(edge.to.kind.as_str(), "AWS::IoTSiteWise::Workspace");
        let workspace = edge
            .to
            .id
            .as_str()
            .rsplit('/')
            .next()
            .ok_or("workspace suffix absent")?;
        assert!(edge.from.id.as_str().contains(workspace));
    }
    let nodes = crate::test_store::projection_resources(&scenario.store, None, 30).await?;
    assert_eq!(nodes.len(), 13);
    reader.close().await;
    scenario.finish().await?;
    Ok(())
}

async fn consume_lease(
    scenario: &mut Scenario<'_, '_>,
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    lease: inventory_engine::inventory::WorkLease,
    requests: &mut BTreeSet<(String, String, String, bool)>,
) -> TestResult {
    let operation = lease.scope().operation().as_str().to_owned();
    let plan = plan(catalog, "iotsitewise", &operation)?;
    let request = scenario.request(plan, &lease)?;
    let later = lease.token().is_some();
    let source = dataset_source(&lease, &operation)?;
    let workspace = definition_workspace(&lease, &operation, &source)?;
    assert!(requests.insert((operation.clone(), source.clone(), workspace.clone(), later)));
    let (items, rows) = summaries(&operation, &source, &workspace)?;
    let response = if later {
        json!({items:rows})
    } else {
        json!({items:[],"nextToken":"resume-definitions"})
    };
    let keys = scenario
        .apply(catalog, plan, lease, &request, response)
        .await?;
    let wire = scenario.last_request()?;
    assert_wire(&wire, &operation, &source, &workspace, later)?;
    assert_time_series_keys(&keys, &operation, later);
    Ok(())
}

fn dataset_source(
    lease: &inventory_engine::inventory::WorkLease,
    operation: &str,
) -> TestResult<String> {
    if operation != "ListDatasets" {
        return Ok(String::new());
    }
    let source = lease
        .scope()
        .branch()
        .ok_or("dataset list branch absent")?
        .to_owned();
    assert!(["KENDRA", "SITEWISE"].contains(&source.as_str()));
    assert_eq!(lease.scope().parent().is_some(), source == "SITEWISE");
    assert_eq!(lease.scope().branch(), Some(source.as_str()));
    Ok(source)
}

fn definition_workspace(
    lease: &inventory_engine::inventory::WorkLease,
    operation: &str,
    source: &str,
) -> TestResult<String> {
    if !matches!(operation, "ListPipelines" | "ListTasks") && source != "SITEWISE" {
        return Ok(String::new());
    }
    let parent = lease.scope().parent().ok_or("definition lost workspace")?;
    let name = parent
        .id
        .as_str()
        .rsplit('/')
        .next()
        .ok_or("workspace path label absent")?
        .to_owned();
    assert!(WORKSPACES.contains(&name.as_str()));
    assert_eq!(
        parent.id.as_str(),
        arn("iotsitewise", &format!("workspace/{name}"))
    );
    Ok(name)
}

fn assert_wire(
    wire: &crate::sdk_test_support::CapturedRequest,
    operation: &str,
    source: &str,
    workspace: &str,
    later: bool,
) -> TestResult {
    assert_eq!(wire.method, http::Method::GET);
    if later {
        assert_eq!(query(wire, "nextToken")?, "resume-definitions");
    }
    assert_dataset_wire(wire, operation, source, workspace)?;
    assert_definition_wire(wire, operation, workspace)?;
    if operation == "ListTimeSeries" {
        assert!(wire.uri.query().is_none_or(|query| {
            [
                "assetId=",
                "aliasPrefix=",
                "timeSeriesType=",
                "workspaceName=",
            ]
            .iter()
            .all(|filter| !query.contains(filter))
        }));
    }
    Ok(())
}

fn assert_dataset_wire(
    wire: &crate::sdk_test_support::CapturedRequest,
    operation: &str,
    source: &str,
    workspace: &str,
) -> TestResult {
    if operation != "ListDatasets" {
        return Ok(());
    }
    assert_eq!(query(wire, "sourceType")?, source);
    assert!(
        wire.uri
            .query()
            .is_none_or(|query| !query.contains("datasetType="))
    );
    if source == "SITEWISE" {
        assert_eq!(query(wire, "workspaceName")?, workspace);
    } else {
        assert!(
            wire.uri
                .query()
                .is_none_or(|query| !query.contains("workspaceName="))
        );
    }
    Ok(())
}

fn assert_definition_wire(
    wire: &crate::sdk_test_support::CapturedRequest,
    operation: &str,
    workspace: &str,
) -> TestResult {
    if matches!(operation, "ListPipelines" | "ListTasks") {
        assert_eq!(
            wire.uri
                .path()
                .split('/')
                .nth(2)
                .ok_or("workspace path label absent")?,
            workspace
        );
    }
    Ok(())
}

fn assert_time_series_keys(
    keys: &[inventory_core::inventory::ResourceKey],
    operation: &str,
    later: bool,
) {
    if later && operation == "ListTimeSeries" {
        assert_eq!(
            keys.iter()
                .map(|key| key.id.as_str())
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([
                "arn:aws:iotsitewise:us-east-1:123456789012:time-series/66666666-6666-4666-8666-666666666666",
                "arn:aws:iotsitewise:us-east-1:123456789012:time-series/77777777-7777-4777-8777-777777777777"
            ])
        );
    }
}

fn summaries(
    operation: &str,
    source: &str,
    workspace: &str,
) -> TestResult<(&'static str, Vec<Json>)> {
    Ok(match operation {
        "ListWorkspaces" => ("workspaceSummaries", WORKSPACES.iter().map(|name| json!({"name":name,"arn":arn("iotsitewise", &format!("workspace/{name}")),"status":{"state":"ACTIVE"},"createdAt":1.0,"updatedAt":2.0})).collect()),
        "ListApplications" => ("applications", WORKSPACES.iter().zip(IDS).map(|(name, id)| json!({"id":id,"arn":arn("iotsitewise", &format!("application/app-{name}")),"name":format!("app-{name}"),"workspaceName":name,"status":"ACTIVE","createdAt":1.0})).collect()),
        "ListDatasets" => {
            let id = match (source, workspace) {
                ("KENDRA", "") => DATASET_IDS[0],
                ("SITEWISE", "factory-a") => DATASET_IDS[1],
                ("SITEWISE", "factory-b") => DATASET_IDS[2],
                _ => return Err("unexpected source and workspace pair".into()),
            };
            ("datasetSummaries", vec![json!({"id":id,"arn":arn("iotsitewise", &format!("dataset/{id}")),"name":source,"description":"metadata only","sourceType":source,"creationDate":1.0,"lastUpdateDate":2.0,"status":{"state":"ACTIVE"},"enrichmentStatus":{"video":{"status":"NOT_ENRICHED","lastEnrichedAt":2.0}}})])
        },
        "ListPipelines" => ("pipelineSummaries", vec![json!({"pipelineName":"shared","pipelineArn":arn("iotsitewise", &format!("workspace/{workspace}/pipeline/shared")),"version":"1","status":{"state":"ACTIVE"},"createdAt":1.0,"updatedAt":2.0})]),
        "ListTasks" => ("taskSummaries", vec![json!({"taskName":"shared","taskArn":arn("iotsitewise", &format!("workspace/{workspace}/task/shared")),"version":"1","status":{"state":"ACTIVE"},"createdAt":1.0,"updatedAt":2.0})]),
        "ListTimeSeries" => ("TimeSeriesSummaries", IDS.iter().map(|id| json!({"timeSeriesId":id,"timeSeriesArn":arn("iotsitewise", &format!("time-series/{id}")),"dataType":"DOUBLE","timeSeriesCreationDate":1.0,"timeSeriesLastUpdateDate":2.0})).collect()),
        _ => return Err(format!("forbidden definition/content/execution call {operation}").into()),
    })
}
