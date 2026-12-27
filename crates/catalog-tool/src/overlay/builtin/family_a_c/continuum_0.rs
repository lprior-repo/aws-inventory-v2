use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListCollectors",
            OperationOverlay {
                queryable: vec![path("collectorArn")?],
                ..super::regional_arn("items", "collectorArn", None)?
            },
        ),
        arn_listing("ListEnvironments", "items", "environmentArn", "nextToken")?,
        arn_listing("ListIntegrations", "items", "integrationArn", "nextToken")?,
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateCollector",
    "CreateCodeFinding",
    "CreateCodeScan",
    "CreateEnvironment",
    "CreateIntegration",
    "DeleteCollector",
    "DeleteEnvironment",
    "DeleteIntegration",
    "DisassociateCollector",
    "GetCodeFinding",
    "GetCodeIssue",
    "GetCodeIssueArtifact",
    "GetCodeScan",
    "GetCollector",
    "GetCollectorDataAccessAuthorization",
    "GetEnvironment",
    "GetIntegration",
    "GetResourcePolicy",
    "ListAssociatedCollectors",
    "ListAssociatedEnvironments",
    "ListCodeFindings",
    "ListCodeIssueArtifacts",
    "ListCodeIssues",
    "ListCodeScans",
    "PutResourcePolicy",
    "StartIntegrationAuthorization",
    "UpdateCollector",
    "UpdateEnvironment",
    "UpdateIntegration",
];

reviewed_deferrals! {
    "CreateCollector" => Output("collectorId, collectorArn, type, status, createdAt", "Creates the Collector for the caller's account. Provisions an AWS Config service-linked recorder using the caller's federated access session and begins recording infrastructure changes."),
}
