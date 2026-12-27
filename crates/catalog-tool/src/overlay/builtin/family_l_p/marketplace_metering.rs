use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(&["BatchMeterUsage", "RegisterUsage"], DenyReason::Mutating),
    Group::defer(
        &["MeterUsage", "ResolveCustomer"],
        "Metering submits billable consumption or resolves a supplied registration token; no metadata resource discovery exists.",
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("marketplace-metering", GROUPS, &[])
}
