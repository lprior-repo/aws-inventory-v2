use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("UpdateAlias", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateCapacityProvider",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateCodeSigningConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateEventSourceMapping",
            lowering::denied(DenyReason::Mutating),
        ),
        ("UpdateFunctionCode", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateFunctionConfiguration",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateFunctionEventInvokeConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateFunctionUrlConfig",
            lowering::denied(DenyReason::Mutating),
        ),
    ])
}
