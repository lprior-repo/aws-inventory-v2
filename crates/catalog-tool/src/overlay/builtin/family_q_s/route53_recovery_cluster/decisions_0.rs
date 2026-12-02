use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "ListRoutingControls",
        "Data-plane API requires a cluster endpoint from recovery-control-config DescribeCluster.ClusterEndpoints rather than the fixed regional endpoint. The current route catalog has no parent-derived endpoint injection; the configuration API ListRoutingControls is the safe root.",
    )],
    denied: &[(
        DenyReason::Mutating,
        &["UpdateRoutingControlState", "UpdateRoutingControlStates"],
    )],
};
