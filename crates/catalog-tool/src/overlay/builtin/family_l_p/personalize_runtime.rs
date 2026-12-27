use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Paid) => [GetActionRecommendations, GetPersonalizedRanking, GetRecommendations],
};

define_overlay!("personalize-runtime", GROUPS, &[]);
