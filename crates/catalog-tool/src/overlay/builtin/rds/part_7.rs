use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("RebootDBShardGroup", denied(DenyReason::Mutating)),
        ("RegisterDBProxyTargets", denied(DenyReason::Mutating)),
        ("RemoveFromGlobalCluster", denied(DenyReason::Mutating)),
        ("RemoveRoleFromDBCluster", denied(DenyReason::Mutating)),
        ("RemoveRoleFromDBInstance", denied(DenyReason::Mutating)),
        (
            "RemoveSourceIdentifierFromSubscription",
            denied(DenyReason::Mutating),
        ),
        ("RemoveTagsFromResource", denied(DenyReason::Mutating)),
        ("ResetDBClusterParameterGroup", denied(DenyReason::Mutating)),
        ("ResetDBParameterGroup", denied(DenyReason::Mutating)),
        ("RestoreDBClusterFromS3", denied(DenyReason::Mutating)),
        ("RestoreDBClusterFromSnapshot", denied(DenyReason::Mutating)),
        (
            "RestoreDBClusterToPointInTime",
            denied(DenyReason::Mutating),
        ),
        (
            "RestoreDBInstanceFromDBSnapshot",
            denied(DenyReason::Mutating),
        ),
        ("RestoreDBInstanceFromS3", denied(DenyReason::Mutating)),
        (
            "RestoreDBInstanceToPointInTime",
            denied(DenyReason::Mutating),
        ),
        ("RevokeDBSecurityGroupIngress", denied(DenyReason::Mutating)),
        ("StartActivityStream", denied(DenyReason::Mutating)),
        ("StartDBCluster", denied(DenyReason::Mutating)),
        ("StartDBInstance", denied(DenyReason::Mutating)),
        (
            "StartDBInstanceAutomatedBackupsReplication",
            denied(DenyReason::Mutating),
        ),
    ])
}
