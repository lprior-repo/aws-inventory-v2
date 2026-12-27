use super::support::*;

plans! { part_0 {
    ("ListCollectors", project!(super::regional_arn("items", "collectorArn", None)?, ["collectorArn"])),
    arn_listing("ListEnvironments", "items", "environmentArn", "nextToken")?,
    arn_listing("ListIntegrations", "items", "integrationArn", "nextToken")?,
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    AssociateCollector, CreateCodeFinding, CreateCodeScan, CreateEnvironment, CreateIntegration,
    DeleteCollector, DeleteEnvironment, DeleteIntegration, DisassociateCollector, GetCodeFinding,
    GetCodeIssue, GetCodeIssueArtifact, GetCodeScan, GetCollector,
    GetCollectorDataAccessAuthorization, GetEnvironment, GetIntegration, GetResourcePolicy,
    ListAssociatedCollectors, ListAssociatedEnvironments, ListCodeFindings, ListCodeIssueArtifacts,
    ListCodeIssues, ListCodeScans, PutResourcePolicy, StartIntegrationAuthorization,
    UpdateCollector, UpdateEnvironment, UpdateIntegration,
}

reviewed_deferrals! {
    "CreateCollector" => Output("collectorId, collectorArn, type, status, createdAt", "Creates the Collector for the caller's account. Provisions an AWS Config service-linked recorder using the caller's federated access session and begins recording infrastructure changes."),
}
