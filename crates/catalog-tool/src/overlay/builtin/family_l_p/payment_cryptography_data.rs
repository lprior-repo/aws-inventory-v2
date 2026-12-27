use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Paid) => [
        DecryptData, EncryptData, GenerateAs2805KekValidation, GenerateAuthRequestCryptogram,
        GenerateCardValidationData, GenerateMac, GenerateMacEmvPinChange, GeneratePinData,
        ReEncryptData, TranslateKeyMaterial, TranslatePinData, VerifyAuthRequestCryptogram,
        VerifyCardValidationData, VerifyMac, VerifyPinData,
    ],
};

define_overlay!("payment-cryptography-data", GROUPS, &[]);
