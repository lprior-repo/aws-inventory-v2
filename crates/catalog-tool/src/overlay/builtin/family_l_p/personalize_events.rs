use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[Group::deny(
    ops![
        PutActionInteractions,
        PutActions,
        PutEvents,
        PutItems,
        PutUsers
    ],
    DenyReason::Mutating,
)];

define_overlay!("personalize-events", GROUPS, &[]);
