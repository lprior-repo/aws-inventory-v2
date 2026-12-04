use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "StartMessageMoveTask",
            lowering::denied(DenyReason::Mutating),
        ),
        ("TagQueue", lowering::denied(DenyReason::Mutating)),
        ("UntagQueue", lowering::denied(DenyReason::Mutating)),
    ])
}
