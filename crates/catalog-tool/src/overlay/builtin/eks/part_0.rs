use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ActivateCertificateAuthority",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "AssociateAccessPolicy",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "AssociateEncryptionConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "AssociateIdentityProviderConfig",
            lowering::denied(DenyReason::Mutating),
        ),
        ("CancelUpdate", lowering::denied(DenyReason::Mutating)),
        ("CreateAccessEntry", lowering::denied(DenyReason::Mutating)),
        ("CreateAddon", lowering::denied(DenyReason::Mutating)),
        ("CreateCapability", lowering::denied(DenyReason::Mutating)),
        (
            "CreateCertificateAuthority",
            lowering::denied(DenyReason::Mutating),
        ),
        ("CreateCluster", lowering::denied(DenyReason::Mutating)),
        (
            "CreateEksAnywhereSubscription",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "CreateFargateProfile",
            lowering::denied(DenyReason::Mutating),
        ),
        ("CreateNodegroup", lowering::denied(DenyReason::Mutating)),
        (
            "CreatePodIdentityAssociation",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DeleteAccessEntry", lowering::denied(DenyReason::Mutating)),
        ("DeleteAddon", lowering::denied(DenyReason::Mutating)),
        ("DeleteCapability", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteCertificateAuthority",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DeleteCluster", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteEksAnywhereSubscription",
            lowering::denied(DenyReason::Mutating),
        ),
    ])
}
