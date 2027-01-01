service_policy! { "continuum";
    calls plans [
        ("ListCollectors", arn_query("items", "collectorArn", &None, &["collectorArn"])?),
        arn_listing("ListEnvironments", "items", "environmentArn", "nextToken")?,
        arn_listing("ListIntegrations", "items", "integrationArn", "nextToken")?,
    ]
    review {
        "CreateCollector" => Output("collectorId, collectorArn, type, status, createdAt", "Creates the Collector for the caller's account. Provisions an AWS Config service-linked recorder using the caller's federated access session and begins recording infrastructure changes."),
    }
    model [
        AssociateCollector, CreateCodeFinding, CreateCodeScan, CreateEnvironment, CreateIntegration,
        DeleteCollector, DeleteEnvironment, DeleteIntegration, DisassociateCollector, GetCodeFinding,
        GetCodeIssue, GetCodeIssueArtifact, GetCodeScan, GetCollector,
        GetCollectorDataAccessAuthorization, GetEnvironment, GetIntegration, GetResourcePolicy,
        ListAssociatedCollectors, ListAssociatedEnvironments, ListCodeFindings, ListCodeIssueArtifacts,
        ListCodeIssues, ListCodeScans, PutResourcePolicy, StartIntegrationAuthorization,
        UpdateCollector, UpdateEnvironment, UpdateIntegration,
    ]
}
