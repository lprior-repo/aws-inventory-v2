use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[Group::deny(
    &[
        "GetActionRecommendations",
        "GetPersonalizedRanking",
        "GetRecommendations",
    ],
    DenyReason::Paid,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("personalize-runtime", GROUPS, &[])
}
