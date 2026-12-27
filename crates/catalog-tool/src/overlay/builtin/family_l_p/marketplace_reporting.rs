use super::policy::Group;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    defer("Buyer dashboard is an embedded commerce-report URL, not resource inventory.") => [
        GetBuyerDashboard,
    ],
};

define_overlay!("marketplace-reporting", GROUPS, &[]);
