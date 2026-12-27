use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "uxc",
        Vec::new(),
        &[
            (
                "GetAccountCustomizations",
                Policy::Custom(
                    "Account customization is a singleton with no returned account/resource identity; service lists are reference data.",
                ),
            ),
            ("ListServices", Policy::ReferenceData),
            ("UpdateAccountCustomizations", Policy::Mutating),
        ],
    )
}
