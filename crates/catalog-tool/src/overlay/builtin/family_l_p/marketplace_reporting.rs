use super::policy::{Group, compile};
use crate::overlay::{NameError, ServiceOverlay};

const GROUPS: &[Group] = &[Group::defer(
    &["GetBuyerDashboard"],
    "Buyer dashboard is an embedded commerce-report URL, not resource inventory.",
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("marketplace-reporting", GROUPS, &[])
}
