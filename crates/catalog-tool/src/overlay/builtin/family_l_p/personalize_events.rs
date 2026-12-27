use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[Group::deny(
    &[
        "PutActionInteractions",
        "PutActions",
        "PutEvents",
        "PutItems",
        "PutUsers",
    ],
    DenyReason::Mutating,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("personalize-events", GROUPS, &[])
}
