use super::super::construction::{Inventory, arn, key};
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] = &[
    arn("DescribeActionTargets", "ActionTargets", "ActionTargetArn"),
    arn(
        "GetEnabledStandards",
        "StandardsSubscriptions",
        "StandardsSubscriptionArn",
    ),
    arn(
        "ListFindingAggregators",
        "FindingAggregators",
        "FindingAggregatorArn",
    ),
    key("ListMembers", "Members", &["AccountId"]),
    arn(
        "ListConfigurationPolicies",
        "ConfigurationPolicySummaries",
        "Arn",
    )
    .scope(Scope::HomeRegion),
    arn("ListAutomationRules", "AutomationRulesMetadata", "RuleArn"),
    arn("ListEnabledProductsForImport", "ProductSubscriptions", "$"),
    arn("DescribeHub", "$", "HubArn").none(),
    arn("GetInsights", "Insights", "InsightArn"),
    arn("ListAggregatorsV2", "AggregatorsV2", "AggregatorV2Arn"),
];
