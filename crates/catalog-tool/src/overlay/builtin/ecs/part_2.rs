use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateExpressGatewayService",
            lowering::denied(DenyReason::Mutating),
        ),
        ("CreateGateway", lowering::denied(DenyReason::Mutating)),
        ("CreateService", lowering::denied(DenyReason::Mutating)),
        ("CreateTaskSet", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteAccountSetting",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DeleteAttributes", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteCapacityProvider",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DeleteCluster", lowering::denied(DenyReason::Mutating)),
        ("DeleteDaemon", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteDaemonTaskDefinition",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteExpressGatewayService",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DeleteGateway", lowering::denied(DenyReason::Mutating)),
        ("DeleteService", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteTaskDefinitions",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DeleteTaskSet", lowering::denied(DenyReason::Mutating)),
        (
            "DeregisterContainerInstance",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeregisterTaskDefinition",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DisassociateGatewayFromCluster",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DiscoverPollEndpoint",
            lowering::denied(DenyReason::ReferenceData),
        ),
        ("ExecuteCommand", lowering::denied(DenyReason::Mutating)),
    ])
}
