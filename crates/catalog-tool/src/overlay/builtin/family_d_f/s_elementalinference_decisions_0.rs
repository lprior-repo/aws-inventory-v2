use super::support::{Review, decisions};
decisions! {
    "GetQuestionSet" => Review::requires("id", "Retrieves information about the specified question set at one version. By default, GetQuestionSet returns the DRAFT version. To retrieve a published version, specify questionSetVersion."),
}
