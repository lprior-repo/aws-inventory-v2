use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            DeleteLexicon,
            CreateVoice,
            DeleteVoice,
            PutLexicon,
            StartSpeechSynthesisStream,
            TagResource,
            UntagResource
        ],
        DenyReason::Mutating,
    ),
    Group::deny(ops![DescribeVoices], DenyReason::ReferenceData),
    Group::deny(ops![GetLexicon], DenyReason::Content),
    Group::context(ops![GetSpeechSynthesisTask], "TaskId"),
    Group::summary(ops![ListSpeechSynthesisTasks]),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
    Group::deny(
        ops![StartSpeechSynthesisTask, SynthesizeSpeech],
        DenyReason::Paid,
    ),
    Group::defer(
        ops![GetVoice],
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

define_overlay!("polly", GROUPS, RESOURCES);
