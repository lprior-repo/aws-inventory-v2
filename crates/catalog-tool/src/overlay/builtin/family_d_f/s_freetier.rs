use super::support::deferred_only;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    deferred_only("freetier", &[super::s_freetier_decisions_0::ENTRIES])
}
