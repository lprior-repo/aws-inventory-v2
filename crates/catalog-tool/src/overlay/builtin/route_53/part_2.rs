use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateVPCWithHostedZone",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "ChangeCidrCollection",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "ChangeResourceRecordSets",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "ChangeTagsForResource",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "CreateCidrCollection",
            lowering::denied(DenyReason::Mutating),
        ),
        ("CreateHealthCheck", lowering::denied(DenyReason::Mutating)),
        ("CreateHostedZone", lowering::denied(DenyReason::Mutating)),
        (
            "CreateKeySigningKey",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "CreateQueryLoggingConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "CreateResourceRecordSetProtections",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "CreateReusableDelegationSet",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "CreateTrafficPolicy",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "CreateTrafficPolicyInstance",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "CreateTrafficPolicyVersion",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "CreateVPCAssociationAuthorization",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeactivateKeySigningKey",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeleteCidrCollection",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DeleteHealthCheck", lowering::denied(DenyReason::Mutating)),
        ("DeleteHostedZone", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteKeySigningKey",
            lowering::denied(DenyReason::Mutating),
        ),
    ])
}
