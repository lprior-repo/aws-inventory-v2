use super::super::construction::{Inventory, ResourceIdentity};
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "DescribeActionTargets",
        items: "ActionTargets",
        identity: ResourceIdentity::Arn("ActionTargetArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "GetEnabledStandards",
        items: "StandardsSubscriptions",
        identity: ResourceIdentity::Arn("StandardsSubscriptionArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListFindingAggregators",
        items: "FindingAggregators",
        identity: ResourceIdentity::Arn("FindingAggregatorArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListMembers",
        items: "Members",
        identity: ResourceIdentity::Key(&["AccountId"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListConfigurationPolicies",
        items: "ConfigurationPolicySummaries",
        identity: ResourceIdentity::Arn("Arn"),
        scope: Scope::HomeRegion,
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAutomationRules",
        items: "AutomationRulesMetadata",
        identity: ResourceIdentity::Arn("RuleArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListEnabledProductsForImport",
        items: "ProductSubscriptions",
        identity: ResourceIdentity::Arn("$"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "DescribeHub",
        items: "$",
        identity: ResourceIdentity::Arn("HubArn"),
        ..Inventory::NONE_REGION
    },
    Inventory {
        operation: "GetInsights",
        items: "Insights",
        identity: ResourceIdentity::Arn("InsightArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAggregatorsV2",
        items: "AggregatorsV2",
        identity: ResourceIdentity::Arn("AggregatorV2Arn"),
        ..Inventory::NEXT_REGION
    },
];
