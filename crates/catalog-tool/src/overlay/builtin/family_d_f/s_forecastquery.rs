use super::support::denied_only;
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    denied_only(
        "forecastquery",
        &[
            ("QueryForecast", DenyReason::Paid),
            ("QueryWhatIfForecast", DenyReason::Paid),
        ],
    )
}
