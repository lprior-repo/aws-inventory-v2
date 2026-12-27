use super::policy::{Group, compile};
use crate::overlay::{NameError, ServiceOverlay};

const GROUPS: &[Group] = &[Group::defer(
    &["GetEntitlements"],
    "GetEntitlements requires seller ProductCode; no product discovery or account-scoped inventory operation supplies it.",
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("marketplace-entitlement-service", GROUPS, &[])
}
