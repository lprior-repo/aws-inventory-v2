service_policy! { "amp";
    calls plans [
        ("DescribeScraper", denied(DenyReason::Content)),
        ("DescribeWorkspace", arn_expanded_tagged("workspace", "arn", &None, &["arn"], &expanded_tagged(&("workspaceId", "ListWorkspaces", "workspaceId"), "tags"))?),
        ("ListAnomalyDetectors", arn_expanded_tagged("anomalyDetectors", "arn", &NEXT_TOKEN, &["arn"], &expanded_tagged(&("workspaceId", "ListWorkspaces", "workspaceId"), "tags"))?),
        ("ListRuleGroupsNamespaces", arn_expanded_tagged("ruleGroupsNamespaces", "arn", &NEXT_TOKEN, &["arn"], &expanded_tagged(&("workspaceId", "ListWorkspaces", "workspaceId"), "tags"))?),
        ("ListScrapers", arn_tagged("scrapers", "arn", &NEXT_TOKEN, &["arn"], "tags")?),
        ("ListWorkspaces", arn_tagged("workspaces", "arn", &NEXT_TOKEN, &["arn"], "tags")?),
    ]
    review {
        "CreateAlertManagerDefinition" => Requires(&["workspaceId", "data"], "The CreateAlertManagerDefinition operation creates the alert manager definition in a workspace. If a workspace already has an alert manager definition, don't use this operation to update it. Instead, use PutAlertManagerDefinition…"),
        "CreateWorkspace" => Output("workspaceId, arn, status, tags, kmsKeyArn", "Creates a Prometheus workspace. A workspace is a logical space dedicated to the storage and querying of Prometheus metrics. You can have one or more workspaces in each Region in your account."),
        "DescribeRuleGroupsNamespace" => Requires(&["workspaceId", "name"], "Returns complete information about one rule groups namespace. To retrieve a list of rule groups namespaces, use ListRuleGroupsNamespaces ."),
        "GetDefaultScraperConfiguration" => Output("configuration", "The GetDefaultScraperConfiguration operation returns the default scraper configuration used when Amazon EKS creates a scraper for you."),
        "PutAlertManagerDefinition" => Requires(&["workspaceId", "data"], "Updates an existing alert manager definition in a workspace. If the workspace does not already have an alert manager definition, don't use this operation to create it. Instead, use CreateAlertManagerDefinition ."),
        "PutAnomalyDetector" => Requires(&["workspaceId", "anomalyDetectorId", "configuration"], "When you call PutAnomalyDetector , the operation creates a new anomaly detector if one doesn't exist, or updates an existing one. Each call to this operation triggers a complete retraining of the detector, which includes querying…"),
    }
    model [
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
    ]
}
