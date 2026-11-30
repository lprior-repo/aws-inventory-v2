use super::super::construction::Decision;
use crate::classes::DenyReason;

pub(super) const DECISIONS: &[(&str, Decision)] = &[
    (
        "UpdateOutpostResolver",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateResolverConfig",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateResolverDnssecConfig",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateResolverEndpoint",
        Decision::Denied(DenyReason::Mutating),
    ),
    ("UpdateResolverRule", Decision::Denied(DenyReason::Mutating)),
    (
        "ListFirewallRuleDomains",
        Decision::Deferred(
            "Requires a firewall rule group identifier not supplied by a reviewed inventory binding; domain members lack a complete root-resource identity.",
        ),
    ),
];
