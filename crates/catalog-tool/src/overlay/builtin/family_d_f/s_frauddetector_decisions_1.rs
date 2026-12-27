use super::support::{Review, decisions};
decisions! {
    "GetKMSEncryptionKey" => Review::summary("Gets the encryption key if a KMS key has been specified to be used to encrypt content in Amazon Fraud Detector."),
    "GetVariables" => Review::custom("Variable.defaultValue may contain customer content; variable configuration is not an authorization to read stored default data.", "Gets all of the variables or the specific variable."),
}
