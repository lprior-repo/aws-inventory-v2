use super::*;
#[tokio::test]
async fn given_a_native_graph_with_empty_request_parent_field_when_child_work_is_attempted_then_no_phantom_endpoint_can_persist()
-> TestResult {
    let bytes = compiled(
        "neptune-graph",
        "2023-11-29",
        &["ListGraphs", "ListPrivateGraphEndpoints"],
        "AWS::NeptuneGraph::Graph",
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let scenario = Scenario::new(&catalog, "neptune-empty-request-parent").await?;
    let root = plan(&catalog, "neptune-graph", "ListGraphs")?;
    scenario.seed(root).await?;
    let lease = scenario.claim().await?;
    let (request, _) = scenario.request(root, &lease).await?;
    let response = json!({"graphs":[{"arn":"arn:aws:neptune-graph:us-east-1:123456789012:graph/g-1234567890","id":""}]});
    scenario
        .apply(&catalog, root, lease, &request, response)
        .await?;
    let resolved_scenario = scenario.reopen(&catalog).await?;
    assert_eq!(
        resolved_scenario
            .stored("AWS::NeptuneGraph::PrivateGraphEndpoint")
            .await?,
        (BTreeSet::new(), BTreeSet::new())
    );
    let pending = resolved_scenario
        .store
        .claim(&resolved_scenario.sweep, 20_000, 10_000)
        .await?;
    assert!(
        pending.is_none(),
        "empty request parent scheduled child work"
    );
    Ok(())
}
