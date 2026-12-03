use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "UpdateContainerInstancesState",
            lowering::denied(DenyReason::Mutating),
        ),
        ("UpdateDaemon", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateExpressGatewayService",
            lowering::denied(DenyReason::Mutating),
        ),
        ("UpdateGateway", lowering::denied(DenyReason::Mutating)),
        ("UpdateService", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateServicePrimaryTaskSet",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateTaskProtection",
            lowering::denied(DenyReason::Mutating),
        ),
        ("UpdateTaskSet", lowering::denied(DenyReason::Mutating)),
    ])
}
