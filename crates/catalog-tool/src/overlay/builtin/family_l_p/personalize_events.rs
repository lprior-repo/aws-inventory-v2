use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [PutActionInteractions, PutActions, PutEvents, PutItems, PutUsers],
};

define_overlay!("personalize-events", GROUPS, &[]);
