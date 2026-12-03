use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "UpdateTableReplicaAutoScaling",
            lowering::denied(DenyReason::Mutating),
        ),
        ("UpdateTimeToLive", lowering::denied(DenyReason::Mutating)),
    ])
}
