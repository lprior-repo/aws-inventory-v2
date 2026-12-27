use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[Group::deny(
    &[
        "DecryptData",
        "EncryptData",
        "GenerateAs2805KekValidation",
        "GenerateAuthRequestCryptogram",
        "GenerateCardValidationData",
        "GenerateMac",
        "GenerateMacEmvPinChange",
        "GeneratePinData",
        "ReEncryptData",
        "TranslateKeyMaterial",
        "TranslatePinData",
        "VerifyAuthRequestCryptogram",
        "VerifyCardValidationData",
        "VerifyMac",
        "VerifyPinData",
    ],
    DenyReason::Paid,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("payment-cryptography-data", GROUPS, &[])
}
