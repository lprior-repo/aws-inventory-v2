use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [BatchMeterUsage, RegisterUsage],
    defer("Metering submits billable consumption or resolves a supplied registration token; no metadata resource discovery exists.") => [
        MeterUsage, ResolveCustomer,
    ],
};

define_overlay!("marketplace-metering", GROUPS, &[]);
