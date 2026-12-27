use super::super::construction::{Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListResolverEndpoints", "ResolverEndpoints", "Arn").query(&["Id"]),
    arn("ListResolverRules", "ResolverRules", "Arn").query(&["ResolverEndpointId", "Id"]),
    key(
        "ListResolverRuleAssociations",
        "ResolverRuleAssociations",
        &["Id"],
    )
    .query(&["ResolverRuleId", "VPCId"]),
    arn(
        "ListResolverQueryLogConfigs",
        "ResolverQueryLogConfigs",
        "Arn",
    )
    .query(&["Id"]),
    key(
        "ListResolverQueryLogConfigAssociations",
        "ResolverQueryLogConfigAssociations",
        &["Id"],
    )
    .query(&["ResolverQueryLogConfigId", "ResourceId"]),
    arn("ListFirewallDomainLists", "FirewallDomainLists", "Arn"),
    arn("ListFirewallRuleGroups", "FirewallRuleGroups", "Arn").query(&["Id"]),
    arn(
        "ListFirewallRuleGroupAssociations",
        "FirewallRuleGroupAssociations",
        "Arn",
    )
    .query(&["FirewallRuleGroupId", "VpcId"]),
    arn("ListOutpostResolvers", "OutpostResolvers", "Arn"),
    key("ListFirewallConfigs", "FirewallConfigs", &["Id"]),
];
