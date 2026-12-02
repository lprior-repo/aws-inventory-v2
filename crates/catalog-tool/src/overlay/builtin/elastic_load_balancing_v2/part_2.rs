use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("ModifyTargetGroup", lowering::denied(DenyReason::Mutating)),
        (
            "ModifyTargetGroupAttributes",
            lowering::denied(DenyReason::Mutating),
        ),
        ("ModifyTrustStore", lowering::denied(DenyReason::Mutating)),
        ("RegisterTargets", lowering::denied(DenyReason::Mutating)),
        (
            "RemoveListenerCertificates",
            lowering::denied(DenyReason::Mutating),
        ),
        ("RemoveTags", lowering::denied(DenyReason::Mutating)),
        (
            "RemoveTrustStoreRevocations",
            lowering::denied(DenyReason::Mutating),
        ),
        ("SetIpAddressType", lowering::denied(DenyReason::Mutating)),
        ("SetRulePriorities", lowering::denied(DenyReason::Mutating)),
        ("SetSecurityGroups", lowering::denied(DenyReason::Mutating)),
        ("SetSubnets", lowering::denied(DenyReason::Mutating)),
    ])
}
