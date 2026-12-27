use super::support::{Review, decisions};
decisions! {
    "GetDirectoryLimits" => Review::summary("Obtains directory limit information for the current Region."),
    "StartADAssessment" => Review::summary("Initiates a directory assessment to validate your self-managed AD environment for hybrid domain join."),
}
