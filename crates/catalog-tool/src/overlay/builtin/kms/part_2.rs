use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "UpdatePrimaryRegion",
            lowering::denied(DenyReason::Mutating),
        ),
        ("Decapsulate", lowering::denied(DenyReason::Secret)),
        ("Decrypt", lowering::denied(DenyReason::Content)),
        ("DeriveSharedSecret", lowering::denied(DenyReason::Secret)),
        ("Encapsulate", lowering::denied(DenyReason::Secret)),
        ("GenerateDataKey", lowering::denied(DenyReason::Secret)),
        ("GenerateDataKeyPair", lowering::denied(DenyReason::Secret)),
        ("GenerateRandom", lowering::denied(DenyReason::Secret)),
        ("Encrypt", lowering::denied(DenyReason::Paid)),
        (
            "GenerateDataKeyPairWithoutPlaintext",
            lowering::denied(DenyReason::Paid),
        ),
        (
            "GenerateDataKeyWithoutPlaintext",
            lowering::denied(DenyReason::Paid),
        ),
        ("GenerateMac", lowering::denied(DenyReason::Paid)),
        ("ReEncrypt", lowering::denied(DenyReason::Paid)),
        ("Sign", lowering::denied(DenyReason::Paid)),
        ("Verify", lowering::denied(DenyReason::Paid)),
        ("VerifyMac", lowering::denied(DenyReason::Paid)),
    ])
}
