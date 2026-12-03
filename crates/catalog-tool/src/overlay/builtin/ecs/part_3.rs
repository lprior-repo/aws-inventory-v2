use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("PutAccountSetting", lowering::denied(DenyReason::Mutating)),
        (
            "PutAccountSettingDefault",
            lowering::denied(DenyReason::Mutating),
        ),
        ("PutAttributes", lowering::denied(DenyReason::Mutating)),
        (
            "PutClusterCapacityProviders",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "RegisterContainerInstance",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "RegisterDaemonTaskDefinition",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "RegisterTaskDefinition",
            lowering::denied(DenyReason::Mutating),
        ),
        ("RunTask", lowering::denied(DenyReason::Mutating)),
        ("StartTask", lowering::denied(DenyReason::Mutating)),
        (
            "StopServiceDeployment",
            lowering::denied(DenyReason::Mutating),
        ),
        ("StopTask", lowering::denied(DenyReason::Mutating)),
        (
            "SubmitAttachmentStateChanges",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "SubmitContainerStateChange",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "SubmitTaskStateChange",
            lowering::denied(DenyReason::Mutating),
        ),
        ("TagResource", lowering::denied(DenyReason::Mutating)),
        ("UntagResource", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateCapacityProvider",
            lowering::denied(DenyReason::Mutating),
        ),
        ("UpdateCluster", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateClusterSettings",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateContainerAgent",
            lowering::denied(DenyReason::Mutating),
        ),
    ])
}
