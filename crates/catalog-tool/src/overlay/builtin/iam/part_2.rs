use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("DeleteSSHPublicKey", denied(DenyReason::Mutating)),
        ("DeleteServerCertificate", denied(DenyReason::Mutating)),
        ("DeleteServiceLinkedRole", denied(DenyReason::Mutating)),
        (
            "DeleteServiceSpecificCredential",
            denied(DenyReason::Mutating),
        ),
        ("DeleteSigningCertificate", denied(DenyReason::Mutating)),
        ("DeleteUser", denied(DenyReason::Mutating)),
        (
            "DeleteUserPermissionsBoundary",
            denied(DenyReason::Mutating),
        ),
        ("DeleteUserPolicy", denied(DenyReason::Mutating)),
        ("DeleteVirtualMFADevice", denied(DenyReason::Mutating)),
        ("DetachGroupPolicy", denied(DenyReason::Mutating)),
        ("DetachRolePolicy", denied(DenyReason::Mutating)),
        ("DetachUserPolicy", denied(DenyReason::Mutating)),
        (
            "DisableOrganizationsRootCredentialsManagement",
            denied(DenyReason::Mutating),
        ),
        (
            "DisableOrganizationsRootSessions",
            denied(DenyReason::Mutating),
        ),
        (
            "DisableOutboundWebIdentityFederation",
            denied(DenyReason::Mutating),
        ),
        ("EnableMFADevice", denied(DenyReason::Mutating)),
        (
            "EnableOrganizationsRootCredentialsManagement",
            denied(DenyReason::Mutating),
        ),
        (
            "EnableOrganizationsRootSessions",
            denied(DenyReason::Mutating),
        ),
        (
            "EnableOutboundWebIdentityFederation",
            denied(DenyReason::Mutating),
        ),
        ("GenerateCredentialReport", denied(DenyReason::Mutating)),
    ])
}
