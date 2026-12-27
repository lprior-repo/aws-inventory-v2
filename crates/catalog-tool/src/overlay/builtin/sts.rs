mod part_0;
use crate::overlay::{NameError, ServiceOverlay};

use super::lowering::{deferrals, reviewed};
use crate::classes::DenyReason;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "sts",
        "2026-11-14",
        "Automated model review; no human approval",
        &[part_0::operations],
        &[(
            DenyReason::Secret,
            &[
                "GetDelegatedAccessToken",
                "GetFederationToken",
                "GetScopedCredentials",
                "GetWebIdentityToken",
            ],
        )],
        deferrals! {
            "GetAccessKeyInfo" => "Output schema, stable identity, required inputs, and relationship fields are not yet individually reviewed.",
        },
    )
}
