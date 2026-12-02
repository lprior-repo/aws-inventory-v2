use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("ModifyDBInstance", denied(DenyReason::Mutating)),
        ("ModifyDBParameterGroup", denied(DenyReason::Mutating)),
        ("ModifyDBProxy", denied(DenyReason::Mutating)),
        ("ModifyDBProxyEndpoint", denied(DenyReason::Mutating)),
        ("ModifyDBProxyTargetGroup", denied(DenyReason::Mutating)),
        ("ModifyDBRecommendation", denied(DenyReason::Mutating)),
        ("ModifyDBShardGroup", denied(DenyReason::Mutating)),
        ("ModifyDBSnapshot", denied(DenyReason::Mutating)),
        ("ModifyDBSnapshotAttribute", denied(DenyReason::Mutating)),
        ("ModifyDBSubnetGroup", denied(DenyReason::Mutating)),
        ("ModifyEventSubscription", denied(DenyReason::Mutating)),
        ("ModifyGlobalCluster", denied(DenyReason::Mutating)),
        ("ModifyIntegration", denied(DenyReason::Mutating)),
        ("ModifyOptionGroup", denied(DenyReason::Mutating)),
        ("ModifyTenantDatabase", denied(DenyReason::Mutating)),
        ("PromoteReadReplica", denied(DenyReason::Mutating)),
        ("PromoteReadReplicaDBCluster", denied(DenyReason::Mutating)),
        (
            "PurchaseReservedDBInstancesOffering",
            denied(DenyReason::Paid),
        ),
        ("RebootDBCluster", denied(DenyReason::Mutating)),
        ("RebootDBInstance", denied(DenyReason::Mutating)),
    ])
}
