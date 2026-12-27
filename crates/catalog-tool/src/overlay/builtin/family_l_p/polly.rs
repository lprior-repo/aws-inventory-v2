use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "DeleteLexicon",
            "CreateVoice",
            "DeleteVoice",
            "PutLexicon",
            "StartSpeechSynthesisStream",
            "TagResource",
            "UntagResource",
        ],
        DenyReason::Mutating,
    ),
    Group::deny(&["DescribeVoices"], DenyReason::ReferenceData),
    Group::deny(&["GetLexicon"], DenyReason::Content),
    Group::context(&["GetSpeechSynthesisTask"], "TaskId"),
    Group::summary(&["ListSpeechSynthesisTasks"]),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
    Group::deny(
        &["StartSpeechSynthesisTask", "SynthesizeSpeech"],
        DenyReason::Paid,
    ),
    Group::defer(
        &["GetVoice"],
        "Voice response contains secret-bearing member data and is not approved for inventory persistence.",
    ),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListLexicons",
    "Lexicons",
    Id::Arn("Attributes.LexiconArn"),
    Some(("NextToken", "NextToken")),
    &["Attributes.LexiconArn", "Name", "Name"],
    None,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("polly", GROUPS, RESOURCES)
}
