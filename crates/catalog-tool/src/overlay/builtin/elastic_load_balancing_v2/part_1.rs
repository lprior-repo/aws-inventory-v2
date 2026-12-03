use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("AddTags", lowering::denied(DenyReason::Mutating)),
        (
            "AddTrustStoreRevocations",
            lowering::denied(DenyReason::Mutating),
        ),
        ("CreateListener", lowering::denied(DenyReason::Mutating)),
        ("CreateLoadBalancer", lowering::denied(DenyReason::Mutating)),
        ("CreateRule", lowering::denied(DenyReason::Mutating)),
        ("CreateTargetGroup", lowering::denied(DenyReason::Mutating)),
        ("CreateTrustStore", lowering::denied(DenyReason::Mutating)),
        ("DeleteListener", lowering::denied(DenyReason::Mutating)),
        ("DeleteLoadBalancer", lowering::denied(DenyReason::Mutating)),
        ("DeleteRule", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteSharedTrustStoreAssociation",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DeleteTargetGroup", lowering::denied(DenyReason::Mutating)),
        ("DeleteTrustStore", lowering::denied(DenyReason::Mutating)),
        ("DeregisterTargets", lowering::denied(DenyReason::Mutating)),
        (
            "ModifyCapacityReservation",
            lowering::denied(DenyReason::Mutating),
        ),
        ("ModifyIpPools", lowering::denied(DenyReason::Mutating)),
        ("ModifyListener", lowering::denied(DenyReason::Mutating)),
        (
            "ModifyListenerAttributes",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "ModifyLoadBalancerAttributes",
            lowering::denied(DenyReason::Mutating),
        ),
        ("ModifyRule", lowering::denied(DenyReason::Mutating)),
    ])
}
