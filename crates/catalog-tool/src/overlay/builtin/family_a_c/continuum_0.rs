use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateCollector",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is collectorId, collectorArn, type, status, createdAt; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Creates the Collector for the caller's account. Provisions an AWS Config service-linked recorder using the caller's federated access session and begins recording infrastructure changes.",
            ),
        ),
        (
            "ListCollectors",
            OperationOverlay {
                queryable: vec![path("collectorArn")?],
                ..read(
                    "items",
                    Identity::Arn(path("collectorArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "ListEnvironments",
            OperationOverlay {
                queryable: vec![path("environmentArn")?],
                ..read(
                    "items",
                    Identity::Arn(path("environmentArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListIntegrations",
            OperationOverlay {
                queryable: vec![path("integrationArn")?],
                ..read(
                    "items",
                    Identity::Arn(path("integrationArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![])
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
