use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CheckpointDurableExecution",
            lowering::denied(DenyReason::Mutating),
        ),
        ("CreateAlias", lowering::denied(DenyReason::Mutating)),
        (
            "CreateCapacityProvider",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "CreateCodeSigningConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "CreateEventSourceMapping",
            lowering::denied(DenyReason::Mutating),
        ),
        ("CreateFunction", lowering::denied(DenyReason::Mutating)),
        (
            "CreateFunctionUrlConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DeleteAlias", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteCapacityProvider",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteCodeSigningConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteEventSourceMapping",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DeleteFunction", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteFunctionCodeSigningConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteFunctionConcurrency",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteFunctionEventInvokeConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteFunctionUrlConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DeleteLayerVersion", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteProvisionedConcurrencyConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteResourcePolicy",
            lowering::denied(DenyReason::Mutating),
        ),
        ("Invoke", lowering::denied(DenyReason::Mutating)),
    ])
}
