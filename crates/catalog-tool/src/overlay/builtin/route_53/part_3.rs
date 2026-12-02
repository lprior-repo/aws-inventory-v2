use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteQueryLoggingConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteResourceRecordSetProtections",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteReusableDelegationSet",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteTrafficPolicy",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteTrafficPolicyInstance",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteVPCAssociationAuthorization",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DisableHostedZoneDNSSEC",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DisassociateVPCFromHostedZone",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "EnableHostedZoneDNSSEC",
            lowering::denied(DenyReason::Mutating),
        ),
        ("UpdateHealthCheck", lowering::denied(DenyReason::Mutating)),
        (
            "UpdateHostedZoneComment",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateHostedZoneFeatures",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateTrafficPolicyComment",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "UpdateTrafficPolicyInstance",
            lowering::denied(DenyReason::Mutating),
        ),
    ])
}
