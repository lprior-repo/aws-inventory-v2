use crate::classes::DenyReason;

define_overlay! { "payment-cryptography-data";
    deny(DenyReason::Paid) => [
        DecryptData, EncryptData, GenerateAs2805KekValidation, GenerateAuthRequestCryptogram,
        GenerateCardValidationData, GenerateMac, GenerateMacEmvPinChange, GeneratePinData,
        ReEncryptData, TranslateKeyMaterial, TranslatePinData, VerifyAuthRequestCryptogram,
        VerifyCardValidationData, VerifyMac, VerifyPinData,
    ],
}
