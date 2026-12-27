use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        DeleteLexicon, CreateVoice, DeleteVoice, PutLexicon, StartSpeechSynthesisStream,
        TagResource, UntagResource,
    ],
    deny(DenyReason::ReferenceData) => [DescribeVoices],
    deny(DenyReason::Content) => [GetLexicon],
    context("TaskId") => [GetSpeechSynthesisTask],
    summary => [ListSpeechSynthesisTasks],
    context("ResourceArn") => [ListTagsForResource],
    deny(DenyReason::Paid) => [StartSpeechSynthesisTask, SynthesizeSpeech],
    defer("Voice response contains secret-bearing member data and is not approved for inventory persistence.") => [
        GetVoice,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListLexicons", "Lexicons", Id::Arn("Attributes.LexiconArn"), Next,
    &["Attributes.LexiconArn", "Name", "Name"]),
];

define_overlay!("polly", GROUPS, RESOURCES);
