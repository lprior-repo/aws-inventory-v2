use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[
        (
            DenyReason::Secret,
            &["CreateToken", "CreateTokenWithIAM", "RegisterClient"],
        ),
        (DenyReason::Mutating, &["StartDeviceAuthorization"]),
    ],
};
