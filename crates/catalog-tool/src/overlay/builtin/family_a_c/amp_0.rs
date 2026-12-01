use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateAlertManagerDefinition",
            deferred_missing_binding(
                &["workspaceId", "data"],
                "The CreateAlertManagerDefinition operation creates the alert manager definition in a workspace. If a workspace already has an alert manager definition, don't use this operation to update it. Instead, use PutAlertManagerDefinition…",
            ),
        ),
        (
            "CreateWorkspace",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is workspaceId, arn, status, tags, kmsKeyArn; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Creates a Prometheus workspace. A workspace is a logical space dedicated to the storage and querying of Prometheus metrics. You can have one or more workspaces in each Region in your account.",
            ),
        ),
        (
            "DescribeRuleGroupsNamespace",
            deferred_missing_binding(
                &["workspaceId", "name"],
                "Returns complete information about one rule groups namespace. To retrieve a list of rule groups namespaces, use ListRuleGroupsNamespaces .",
            ),
        ),
        ("DescribeScraper", denied(DenyReason::Content)),
        (
            "DescribeWorkspace",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("workspaceId")?,
                    Binding::From {
                        operation: name("ListWorkspaces")?,
                        path: path("workspaceId")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..read(
                    "workspace",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetDefaultScraperConfiguration",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is configuration; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: The GetDefaultScraperConfiguration operation returns the default scraper configuration used when Amazon EKS creates a scraper for you.",
            ),
        ),
        (
            "ListAnomalyDetectors",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("workspaceId")?,
                    Binding::From {
                        operation: name("ListWorkspaces")?,
                        path: path("workspaceId")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..read(
                    "anomalyDetectors",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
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
                bind: [(
                    path("workspaceId")?,
                    Binding::From {
                        operation: name("ListWorkspaces")?,
                        path: path("workspaceId")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..read(
                    "ruleGroupsNamespaces",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListScrapers",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..read(
                    "scrapers",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListWorkspaces",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..read(
                    "workspaces",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "PutAlertManagerDefinition",
            deferred_missing_binding(
                &["workspaceId", "data"],
                "Updates an existing alert manager definition in a workspace. If the workspace does not already have an alert manager definition, don't use this operation to create it. Instead, use CreateAlertManagerDefinition .",
            ),
        ),
        (
            "PutAnomalyDetector",
            deferred_missing_binding(
                &["workspaceId", "anomalyDetectorId", "configuration"],
                "When you call PutAnomalyDetector , the operation creates a new anomaly detector if one doesn't exist, or updates an existing one. Each call to this operation triggers a complete retraining of the detector, which includes querying…",
            ),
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
