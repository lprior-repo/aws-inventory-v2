use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("InvokeAsync", lowering::denied(DenyReason::Mutating)),
        (
            "InvokeWithResponseStream",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "PublishLayerVersion",
            lowering::denied(DenyReason::Mutating),
        ),
        ("PublishVersion", lowering::denied(DenyReason::Mutating)),
        (
            "PutFunctionCodeSigningConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "PutFunctionConcurrency",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "PutFunctionEventInvokeConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "PutFunctionRecursionConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "PutFunctionScalingConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "PutProvisionedConcurrencyConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        ("PutResourcePolicy", lowering::denied(DenyReason::Mutating)),
        (
            "PutRuntimeManagementConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "RemoveLayerVersionPermission",
            lowering::denied(DenyReason::Mutating),
        ),
        ("RemovePermission", lowering::denied(DenyReason::Mutating)),
        (
            "SendDurableExecutionCallbackFailure",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "SendDurableExecutionCallbackHeartbeat",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "SendDurableExecutionCallbackSuccess",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "StopDurableExecution",
            lowering::denied(DenyReason::Mutating),
        ),
        ("TagResource", lowering::denied(DenyReason::Mutating)),
        ("UntagResource", lowering::denied(DenyReason::Mutating)),
    ])
}
