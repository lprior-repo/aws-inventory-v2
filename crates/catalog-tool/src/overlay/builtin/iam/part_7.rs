use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("ResyncMFADevice", denied(DenyReason::Mutating)),
        ("SendDelegationToken", denied(DenyReason::Mutating)),
        ("SetDefaultPolicyVersion", denied(DenyReason::Mutating)),
        (
            "SetSecurityTokenServicePreferences",
            denied(DenyReason::Mutating),
        ),
        ("SimulateCustomPolicy", denied(DenyReason::ReferenceData)),
        ("SimulatePrincipalPolicy", denied(DenyReason::ReferenceData)),
        ("TagInstanceProfile", denied(DenyReason::Mutating)),
        ("TagMFADevice", denied(DenyReason::Mutating)),
        ("TagOpenIDConnectProvider", denied(DenyReason::Mutating)),
        ("TagPolicy", denied(DenyReason::Mutating)),
        ("TagRole", denied(DenyReason::Mutating)),
        ("TagSAMLProvider", denied(DenyReason::Mutating)),
        ("TagServerCertificate", denied(DenyReason::Mutating)),
        ("TagUser", denied(DenyReason::Mutating)),
        ("UntagInstanceProfile", denied(DenyReason::Mutating)),
        ("UntagMFADevice", denied(DenyReason::Mutating)),
        ("UntagOpenIDConnectProvider", denied(DenyReason::Mutating)),
        ("UntagPolicy", denied(DenyReason::Mutating)),
        ("UntagRole", denied(DenyReason::Mutating)),
        ("UntagSAMLProvider", denied(DenyReason::Mutating)),
    ])
}
