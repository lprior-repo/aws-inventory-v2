use super::policy::Group;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[Group::defer(
    ops![GetBuyerDashboard],
    "Buyer dashboard is an embedded commerce-report URL, not resource inventory.",
)];

define_overlay!("marketplace-reporting", GROUPS, &[]);
