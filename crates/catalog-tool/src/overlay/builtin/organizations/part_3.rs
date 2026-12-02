use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "UpdateOrganizationalUnit",
            lowering::denied(DenyReason::Mutating),
        ),
        ("UpdatePolicy", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateResponsibilityTransfer",
            lowering::denied(DenyReason::Mutating),
        ),
    ])
}
