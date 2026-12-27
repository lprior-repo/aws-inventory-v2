use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [DeleteSession, PutSession],
    deny(DenyReason::Content) => [GetSession, RecognizeText, RecognizeUtterance, StartConversation],
};

define_overlay!("lex-runtime-v2", GROUPS, &[]);
