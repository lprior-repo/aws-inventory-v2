use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteStateMachineAlias",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteStateMachineVersion",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "PublishStateMachineVersion",
            lowering::denied(DenyReason::Mutating),
        ),
        ("RedriveExecution", lowering::denied(DenyReason::Mutating)),
        ("SendTaskFailure", lowering::denied(DenyReason::Mutating)),
        ("SendTaskHeartbeat", lowering::denied(DenyReason::Mutating)),
        ("SendTaskSuccess", lowering::denied(DenyReason::Mutating)),
        ("StartExecution", lowering::denied(DenyReason::Mutating)),
        ("StartSyncExecution", lowering::denied(DenyReason::Mutating)),
        ("StopExecution", lowering::denied(DenyReason::Mutating)),
        ("TagResource", lowering::denied(DenyReason::Mutating)),
        ("TestState", lowering::denied(DenyReason::Mutating)),
        ("UntagResource", lowering::denied(DenyReason::Mutating)),
        ("UpdateMapRun", lowering::denied(DenyReason::Mutating)),
        ("UpdateStateMachine", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateStateMachineAlias",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "ValidateStateMachineDefinition",
            lowering::denied(DenyReason::Content),
        ),
    ])
}
