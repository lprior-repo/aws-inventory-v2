use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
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
