use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(&["DeleteSession", "PutSession"], DenyReason::Mutating),
    Group::deny(
        &[
            "GetSession",
            "RecognizeText",
            "RecognizeUtterance",
            "StartConversation",
        ],
        DenyReason::Content,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("lex-runtime-v2", GROUPS, &[])
}
