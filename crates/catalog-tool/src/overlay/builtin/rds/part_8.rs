use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("StartExportTask", denied(DenyReason::Mutating)),
        ("StopActivityStream", denied(DenyReason::Mutating)),
        ("StopDBCluster", denied(DenyReason::Mutating)),
        ("StopDBInstance", denied(DenyReason::Mutating)),
        (
            "StopDBInstanceAutomatedBackupsReplication",
            denied(DenyReason::Mutating),
        ),
        (
            "SwitchoverBlueGreenDeployment",
            denied(DenyReason::Mutating),
        ),
        ("SwitchoverGlobalCluster", denied(DenyReason::Mutating)),
        ("SwitchoverReadReplica", denied(DenyReason::Mutating)),
    ])
}
