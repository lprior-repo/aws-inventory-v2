use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(ops![BatchMeterUsage, RegisterUsage], DenyReason::Mutating),
    Group::defer(
        ops![MeterUsage, ResolveCustomer],
        "Metering submits billable consumption or resolves a supplied registration token; no metadata resource discovery exists.",
    ),
];

define_overlay!("marketplace-metering", GROUPS, &[]);
