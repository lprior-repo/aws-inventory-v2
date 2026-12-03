use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("AddRoleToDBCluster", denied(DenyReason::Mutating)),
        ("AddRoleToDBInstance", denied(DenyReason::Mutating)),
        (
            "AddSourceIdentifierToSubscription",
            denied(DenyReason::Mutating),
        ),
        ("AddTagsToResource", denied(DenyReason::Mutating)),
        (
            "ApplyPendingMaintenanceAction",
            denied(DenyReason::Mutating),
        ),
        (
            "AuthorizeDBSecurityGroupIngress",
            denied(DenyReason::Mutating),
        ),
        ("BacktrackDBCluster", denied(DenyReason::Mutating)),
        ("CancelDBCapacityReservation", denied(DenyReason::Mutating)),
        ("CancelExportTask", denied(DenyReason::Mutating)),
        ("CopyDBClusterParameterGroup", denied(DenyReason::Mutating)),
        ("CopyDBClusterSnapshot", denied(DenyReason::Mutating)),
        ("CopyDBParameterGroup", denied(DenyReason::Mutating)),
        ("CopyDBSnapshot", denied(DenyReason::Mutating)),
        ("CopyOptionGroup", denied(DenyReason::Mutating)),
        ("CreateBlueGreenDeployment", denied(DenyReason::Mutating)),
        ("CreateCustomDBEngineVersion", denied(DenyReason::Mutating)),
        ("CreateDBCapacityReservation", denied(DenyReason::Mutating)),
        ("CreateDBCluster", denied(DenyReason::Mutating)),
        ("CreateDBClusterEndpoint", denied(DenyReason::Mutating)),
        (
            "CreateDBClusterParameterGroup",
            denied(DenyReason::Mutating),
        ),
    ])
}
