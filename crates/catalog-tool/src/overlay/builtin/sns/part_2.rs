use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("UntagResource", lowering::denied(DenyReason::Mutating)),
        (
            "VerifySMSSandboxPhoneNumber",
            lowering::denied(DenyReason::Mutating),
        ),
    ])
}
