use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "ListFirewallRuleDomains",
        "Requires a firewall rule group identifier not supplied by a reviewed inventory binding; domain members lack a complete root-resource identity.",
    )],
    denied: &[(
        DenyReason::Mutating,
        &[
            "UpdateOutpostResolver",
            "UpdateResolverConfig",
            "UpdateResolverDnssecConfig",
            "UpdateResolverEndpoint",
            "UpdateResolverRule",
        ],
    )],
};
