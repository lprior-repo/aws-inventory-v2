use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("UntagResource", lowering::denied(DenyReason::Mutating)),
        ("UpdateAccessEntry", lowering::denied(DenyReason::Mutating)),
        ("UpdateAddon", lowering::denied(DenyReason::Mutating)),
        ("UpdateCapability", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateClusterConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateClusterVersion",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateEksAnywhereSubscription",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateNodegroupConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateNodegroupVersion",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdatePodIdentityAssociation",
            lowering::denied(DenyReason::Mutating),
        ),
    ])
}
