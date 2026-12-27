use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[Group::deny(
    ops![
        GetActionRecommendations,
        GetPersonalizedRanking,
        GetRecommendations
    ],
    DenyReason::Paid,
)];

define_overlay!("personalize-runtime", GROUPS, &[]);
