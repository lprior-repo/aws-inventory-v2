use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListResolverEndpoints",
        items: "ResolverEndpoints",
        identity: ResourceIdentity::Arn("Arn"),
        queryable: &["Id"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListResolverRules",
        items: "ResolverRules",
        identity: ResourceIdentity::Arn("Arn"),
        queryable: &["ResolverEndpointId", "Id"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListResolverRuleAssociations",
        items: "ResolverRuleAssociations",
        identity: ResourceIdentity::Key(&["Id"]),
        queryable: &["ResolverRuleId", "VPCId"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListResolverQueryLogConfigs",
        items: "ResolverQueryLogConfigs",
        identity: ResourceIdentity::Arn("Arn"),
        queryable: &["Id"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListResolverQueryLogConfigAssociations",
        items: "ResolverQueryLogConfigAssociations",
        identity: ResourceIdentity::Key(&["Id"]),
        queryable: &["ResolverQueryLogConfigId", "ResourceId"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListFirewallDomainLists",
        items: "FirewallDomainLists",
        identity: ResourceIdentity::Arn("Arn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListFirewallRuleGroups",
        items: "FirewallRuleGroups",
        identity: ResourceIdentity::Arn("Arn"),
        queryable: &["Id"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListFirewallRuleGroupAssociations",
        items: "FirewallRuleGroupAssociations",
        identity: ResourceIdentity::Arn("Arn"),
        queryable: &["FirewallRuleGroupId", "VpcId"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListOutpostResolvers",
        items: "OutpostResolvers",
        identity: ResourceIdentity::Arn("Arn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListFirewallConfigs",
        items: "FirewallConfigs",
        identity: ResourceIdentity::Key(&["Id"]),
        ..Inventory::NEXT_REGION
    },
];
