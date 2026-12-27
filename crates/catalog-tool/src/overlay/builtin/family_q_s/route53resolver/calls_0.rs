use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListResolverEndpoints",
        "ResolverEndpoints",
        "Arn",
        Inventory::NEXT_REGION,
    )
    .query(&["Id"]),
    Inventory::arn(
        "ListResolverRules",
        "ResolverRules",
        "Arn",
        Inventory::NEXT_REGION,
    )
    .query(&["ResolverEndpointId", "Id"]),
    Inventory::key(
        "ListResolverRuleAssociations",
        "ResolverRuleAssociations",
        &["Id"],
        Inventory::NEXT_REGION,
    )
    .query(&["ResolverRuleId", "VPCId"]),
    Inventory::arn(
        "ListResolverQueryLogConfigs",
        "ResolverQueryLogConfigs",
        "Arn",
        Inventory::NEXT_REGION,
    )
    .query(&["Id"]),
    Inventory::key(
        "ListResolverQueryLogConfigAssociations",
        "ResolverQueryLogConfigAssociations",
        &["Id"],
        Inventory::NEXT_REGION,
    )
    .query(&["ResolverQueryLogConfigId", "ResourceId"]),
    Inventory::arn(
        "ListFirewallDomainLists",
        "FirewallDomainLists",
        "Arn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListFirewallRuleGroups",
        "FirewallRuleGroups",
        "Arn",
        Inventory::NEXT_REGION,
    )
    .query(&["Id"]),
    Inventory::arn(
        "ListFirewallRuleGroupAssociations",
        "FirewallRuleGroupAssociations",
        "Arn",
        Inventory::NEXT_REGION,
    )
    .query(&["FirewallRuleGroupId", "VpcId"]),
    Inventory::arn(
        "ListOutpostResolvers",
        "OutpostResolvers",
        "Arn",
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListFirewallConfigs",
        "FirewallConfigs",
        &["Id"],
        Inventory::NEXT_REGION,
    ),
];
