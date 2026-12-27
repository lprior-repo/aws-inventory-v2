service_decisions! {
    defer {
        GetFirewallDomainList => "Required selectors FirewallDomainListId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members FirewallDomainList. Pinned purpose: Retrieves the specified firewall domain list.",
    }
    deny {
        Mutating => [
            AssociateFirewallRuleGroup, AssociateResolverEndpointIpAddress,
            AssociateResolverQueryLogConfig, AssociateResolverRule, BatchCreateFirewallRule,
            BatchDeleteFirewallRule, BatchUpdateFirewallRule, CreateFirewallDomainList,
            CreateFirewallRule, CreateFirewallRuleGroup, CreateOutpostResolver,
            CreateResolverEndpoint, CreateResolverQueryLogConfig, CreateResolverRule,
            DeleteFirewallDomainList, DeleteFirewallRule, DeleteFirewallRuleGroup,
            DeleteOutpostResolver, DeleteResolverEndpoint, DeleteResolverQueryLogConfig,
            DeleteResolverRule, DisassociateFirewallRuleGroup,
            DisassociateResolverEndpointIpAddress, DisassociateResolverQueryLogConfig,
            DisassociateResolverRule, ImportFirewallDomains, PutFirewallRuleGroupPolicy,
            PutResolverQueryLogConfigPolicy, PutResolverRulePolicy, TagResource, UntagResource,
            UpdateFirewallConfig, UpdateFirewallDomains, UpdateFirewallRule,
            UpdateFirewallRuleGroupAssociation,
        ],
        ReferenceData => [ListFirewallRuleTypes],
    }
}
