use super::policy::Group;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    defer("GetEntitlements requires seller ProductCode; no product discovery or account-scoped inventory operation supplies it.") => [
        GetEntitlements,
    ],
};

define_overlay!("marketplace-entitlement-service", GROUPS, &[]);
