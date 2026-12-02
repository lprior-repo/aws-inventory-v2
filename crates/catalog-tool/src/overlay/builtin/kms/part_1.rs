use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("DeleteAlias", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteCustomKeyStore",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteImportedKeyMaterial",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DisableKey", lowering::denied(DenyReason::Mutating)),
        ("DisableKeyRotation", lowering::denied(DenyReason::Mutating)),
        (
            "DisconnectCustomKeyStore",
            lowering::denied(DenyReason::Mutating),
        ),
        ("EnableKey", lowering::denied(DenyReason::Mutating)),
        ("EnableKeyRotation", lowering::denied(DenyReason::Mutating)),
        ("ImportKeyMaterial", lowering::denied(DenyReason::Mutating)),
        ("PutKeyPolicy", lowering::denied(DenyReason::Mutating)),
        ("ReplicateKey", lowering::denied(DenyReason::Mutating)),
        ("RetireGrant", lowering::denied(DenyReason::Mutating)),
        ("RevokeGrant", lowering::denied(DenyReason::Mutating)),
        ("RotateKeyOnDemand", lowering::denied(DenyReason::Mutating)),
        (
            "ScheduleKeyDeletion",
            lowering::denied(DenyReason::Mutating),
        ),
        ("TagResource", lowering::denied(DenyReason::Mutating)),
        ("UntagResource", lowering::denied(DenyReason::Mutating)),
        ("UpdateAlias", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateCustomKeyStore",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateKeyDescription",
            lowering::denied(DenyReason::Mutating),
        ),
    ])
}
