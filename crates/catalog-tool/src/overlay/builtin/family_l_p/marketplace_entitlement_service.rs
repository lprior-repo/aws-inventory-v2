use super::policy::Group;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[Group::defer(
    ops![GetEntitlements],
    "GetEntitlements requires seller ProductCode; no product discovery or account-scoped inventory operation supplies it.",
)];

define_overlay!("marketplace-entitlement-service", GROUPS, &[]);
