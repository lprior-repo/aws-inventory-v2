use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("UntagServerCertificate", denied(DenyReason::Mutating)),
        ("UntagUser", denied(DenyReason::Mutating)),
        ("UpdateAccessKey", denied(DenyReason::Mutating)),
        ("UpdateAccountPasswordPolicy", denied(DenyReason::Mutating)),
        ("UpdateAssumeRolePolicy", denied(DenyReason::Mutating)),
        ("UpdateDelegationRequest", denied(DenyReason::Mutating)),
        ("UpdateGroup", denied(DenyReason::Mutating)),
        ("UpdateLoginProfile", denied(DenyReason::Mutating)),
        (
            "UpdateOpenIDConnectProviderThumbprint",
            denied(DenyReason::Mutating),
        ),
        ("UpdateRole", denied(DenyReason::Mutating)),
        ("UpdateRoleDescription", denied(DenyReason::Mutating)),
        ("UpdateSAMLProvider", denied(DenyReason::Mutating)),
        ("UpdateSSHPublicKey", denied(DenyReason::Mutating)),
        ("UpdateServerCertificate", denied(DenyReason::Mutating)),
        (
            "UpdateServiceSpecificCredential",
            denied(DenyReason::Mutating),
        ),
        ("UpdateSigningCertificate", denied(DenyReason::Mutating)),
        ("UpdateUser", denied(DenyReason::Mutating)),
        ("UploadSSHPublicKey", denied(DenyReason::Mutating)),
        ("UploadServerCertificate", denied(DenyReason::Mutating)),
        ("UploadSigningCertificate", denied(DenyReason::Mutating)),
    ])
}
