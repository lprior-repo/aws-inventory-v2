use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("DescribeScraper", denied(DenyReason::Content)),
        (
            "DescribeWorkspace",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("workspaceId", "ListWorkspaces", "workspaceId")?,
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..super::regional_arn("workspace", "arn", None)?
            },
        ),
        (
            "ListAnomalyDetectors",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("workspaceId", "ListWorkspaces", "workspaceId")?,
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..super::regional_arn("anomalyDetectors", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListRuleGroupsNamespaces",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("workspaceId", "ListWorkspaces", "workspaceId")?,
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..super::regional_arn(
                    "ruleGroupsNamespaces",
                    "arn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        (
            "ListScrapers",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..super::regional_arn("scrapers", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListWorkspaces",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..super::regional_arn("workspaces", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
    ])
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateAnomalyDetector",
    "CreateLoggingConfiguration",
    "CreateQueryLoggingConfiguration",
    "CreateRuleGroupsNamespace",
    "CreateScraper",
    "DeleteAlertManagerDefinition",
    "DeleteAnomalyDetector",
    "DeleteLoggingConfiguration",
    "DeleteQueryLoggingConfiguration",
    "DeleteResourcePolicy",
    "DeleteRuleGroupsNamespace",
    "DeleteScraper",
    "DeleteScraperLoggingConfiguration",
    "DeleteWorkspace",
    "DescribeAlertManagerDefinition",
    "DescribeAnomalyDetector",
    "DescribeLoggingConfiguration",
    "DescribeQueryLoggingConfiguration",
    "DescribeResourcePolicy",
    "DescribeScraperLoggingConfiguration",
    "DescribeWorkspaceConfiguration",
    "ListTagsForResource",
    "PutResourcePolicy",
    "PutRuleGroupsNamespace",
    "TagResource",
    "UntagResource",
    "UpdateLoggingConfiguration",
    "UpdateQueryLoggingConfiguration",
    "UpdateScraper",
    "UpdateScraperLoggingConfiguration",
    "UpdateWorkspaceAlias",
    "UpdateWorkspaceConfiguration",
];

reviewed_deferrals! {
    "CreateAlertManagerDefinition" => Requires(&["workspaceId", "data"], "The CreateAlertManagerDefinition operation creates the alert manager definition in a workspace. If a workspace already has an alert manager definition, don't use this operation to update it. Instead, use PutAlertManagerDefinition…"),
    "CreateWorkspace" => Output("workspaceId, arn, status, tags, kmsKeyArn", "Creates a Prometheus workspace. A workspace is a logical space dedicated to the storage and querying of Prometheus metrics. You can have one or more workspaces in each Region in your account."),
    "DescribeRuleGroupsNamespace" => Requires(&["workspaceId", "name"], "Returns complete information about one rule groups namespace. To retrieve a list of rule groups namespaces, use ListRuleGroupsNamespaces ."),
    "GetDefaultScraperConfiguration" => Output("configuration", "The GetDefaultScraperConfiguration operation returns the default scraper configuration used when Amazon EKS creates a scraper for you."),
    "PutAlertManagerDefinition" => Requires(&["workspaceId", "data"], "Updates an existing alert manager definition in a workspace. If the workspace does not already have an alert manager definition, don't use this operation to create it. Instead, use CreateAlertManagerDefinition ."),
    "PutAnomalyDetector" => Requires(&["workspaceId", "anomalyDetectorId", "configuration"], "When you call PutAnomalyDetector , the operation creates a new anomaly detector if one doesn't exist, or updates an existing one. Each call to this operation triggers a complete retraining of the detector, which includes querying…"),
}
