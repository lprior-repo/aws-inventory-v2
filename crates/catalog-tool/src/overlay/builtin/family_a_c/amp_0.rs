use super::support::*;

plans! { part_0 {
    ("DescribeScraper", denied(DenyReason::Content)),
    ("DescribeWorkspace", project!(
            super::regional_arn("workspace", "arn", None)?, ["arn"],
            expand: from_binding("workspaceId", "ListWorkspaces", "workspaceId")?, tags: Some(path("tags")?))),
    ("ListAnomalyDetectors", project!(
            super::regional_arn("anomalyDetectors", "arn", Some(("nextToken", "nextToken")))?, ["arn"],
            expand: from_binding("workspaceId", "ListWorkspaces", "workspaceId")?, tags: Some(path("tags")?))),
}}

plans! { part_1 {
    ("ListRuleGroupsNamespaces", project!(
            super::regional_arn("ruleGroupsNamespaces", "arn", Some(("nextToken", "nextToken")))?, ["arn"],
            expand: from_binding("workspaceId", "ListWorkspaces", "workspaceId")?, tags: Some(path("tags")?))),
    ("ListScrapers", project!(
            super::regional_arn("scrapers", "arn", Some(("nextToken", "nextToken")))?, ["arn"], tags: Some(path("tags")?))),
    ("ListWorkspaces", project!(
            super::regional_arn("workspaces", "arn", Some(("nextToken", "nextToken")))?, ["arn"], tags: Some(path("tags")?))),
}}

model_deferrals! { pub(super),
    CreateAnomalyDetector, CreateLoggingConfiguration, CreateQueryLoggingConfiguration,
    CreateRuleGroupsNamespace, CreateScraper, DeleteAlertManagerDefinition, DeleteAnomalyDetector,
    DeleteLoggingConfiguration, DeleteQueryLoggingConfiguration, DeleteResourcePolicy,
    DeleteRuleGroupsNamespace, DeleteScraper, DeleteScraperLoggingConfiguration, DeleteWorkspace,
    DescribeAlertManagerDefinition, DescribeAnomalyDetector, DescribeLoggingConfiguration,
    DescribeQueryLoggingConfiguration, DescribeResourcePolicy, DescribeScraperLoggingConfiguration,
    DescribeWorkspaceConfiguration, ListTagsForResource, PutResourcePolicy, PutRuleGroupsNamespace,
    TagResource, UntagResource, UpdateLoggingConfiguration, UpdateQueryLoggingConfiguration,
    UpdateScraper, UpdateScraperLoggingConfiguration, UpdateWorkspaceAlias,
    UpdateWorkspaceConfiguration,
}

reviewed_deferrals! {
    "CreateAlertManagerDefinition" => Requires(&["workspaceId", "data"], "The CreateAlertManagerDefinition operation creates the alert manager definition in a workspace. If a workspace already has an alert manager definition, don't use this operation to update it. Instead, use PutAlertManagerDefinition…"),
    "CreateWorkspace" => Output("workspaceId, arn, status, tags, kmsKeyArn", "Creates a Prometheus workspace. A workspace is a logical space dedicated to the storage and querying of Prometheus metrics. You can have one or more workspaces in each Region in your account."),
    "DescribeRuleGroupsNamespace" => Requires(&["workspaceId", "name"], "Returns complete information about one rule groups namespace. To retrieve a list of rule groups namespaces, use ListRuleGroupsNamespaces ."),
    "GetDefaultScraperConfiguration" => Output("configuration", "The GetDefaultScraperConfiguration operation returns the default scraper configuration used when Amazon EKS creates a scraper for you."),
    "PutAlertManagerDefinition" => Requires(&["workspaceId", "data"], "Updates an existing alert manager definition in a workspace. If the workspace does not already have an alert manager definition, don't use this operation to create it. Instead, use CreateAlertManagerDefinition ."),
    "PutAnomalyDetector" => Requires(&["workspaceId", "anomalyDetectorId", "configuration"], "When you call PutAnomalyDetector , the operation creates a new anomaly detector if one doesn't exist, or updates an existing one. Each call to this operation triggers a complete retraining of the detector, which includes querying…"),
}
