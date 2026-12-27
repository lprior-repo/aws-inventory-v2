use super::support::denied_only;
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    denied_only(
        "ec2-instance-connect",
        &[
            ("SendSSHPublicKey", DenyReason::Mutating),
            ("SendSerialConsoleSSHPublicKey", DenyReason::Mutating),
        ],
    )
}
