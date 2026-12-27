service_decisions! {
    defer {
        ListFirewallRuleDomains => "Requires a firewall rule group identifier not supplied by a reviewed inventory binding; domain members lack a complete root-resource identity.",
    }
    deny {
        Mutating => [
            UpdateOutpostResolver, UpdateResolverConfig, UpdateResolverDnssecConfig,
            UpdateResolverEndpoint, UpdateResolverRule,
        ],
    }
}
