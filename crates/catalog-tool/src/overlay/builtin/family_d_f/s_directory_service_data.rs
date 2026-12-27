use super::support::deferred_only;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    deferred_only(
        "directory-service-data",
        &[super::s_directory_service_data_decisions_0::ENTRIES],
    )
}
