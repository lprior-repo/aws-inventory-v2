use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("CreateDBClusterSnapshot", denied(DenyReason::Mutating)),
        ("CreateDBInstance", denied(DenyReason::Mutating)),
        ("CreateDBInstanceReadReplica", denied(DenyReason::Mutating)),
        ("CreateDBParameterGroup", denied(DenyReason::Mutating)),
        ("CreateDBProxy", denied(DenyReason::Mutating)),
        ("CreateDBProxyEndpoint", denied(DenyReason::Mutating)),
        ("CreateDBSecurityGroup", denied(DenyReason::Mutating)),
        ("CreateDBShardGroup", denied(DenyReason::Mutating)),
        ("CreateDBSnapshot", denied(DenyReason::Mutating)),
        ("CreateDBSubnetGroup", denied(DenyReason::Mutating)),
        ("CreateEventSubscription", denied(DenyReason::Mutating)),
        ("CreateGlobalCluster", denied(DenyReason::Mutating)),
        ("CreateIntegration", denied(DenyReason::Mutating)),
        ("CreateOptionGroup", denied(DenyReason::Mutating)),
        ("CreateTenantDatabase", denied(DenyReason::Mutating)),
        ("DeleteBlueGreenDeployment", denied(DenyReason::Mutating)),
        ("DeleteCustomDBEngineVersion", denied(DenyReason::Mutating)),
        ("DeleteDBCluster", denied(DenyReason::Mutating)),
        (
            "DeleteDBClusterAutomatedBackup",
            denied(DenyReason::Mutating),
        ),
        ("DeleteDBClusterEndpoint", denied(DenyReason::Mutating)),
    ])
}
