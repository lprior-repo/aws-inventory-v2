use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("CreateSAMLProvider", denied(DenyReason::Mutating)),
        ("CreateServiceLinkedRole", denied(DenyReason::Mutating)),
        (
            "CreateServiceSpecificCredential",
            denied(DenyReason::Mutating),
        ),
        ("CreateUser", denied(DenyReason::Mutating)),
        ("CreateVirtualMFADevice", denied(DenyReason::Mutating)),
        ("DeactivateMFADevice", denied(DenyReason::Mutating)),
        ("DeleteAccessKey", denied(DenyReason::Mutating)),
        ("DeleteAccountAlias", denied(DenyReason::Mutating)),
        ("DeleteAccountPasswordPolicy", denied(DenyReason::Mutating)),
        ("DeleteGroup", denied(DenyReason::Mutating)),
        ("DeleteGroupPolicy", denied(DenyReason::Mutating)),
        ("DeleteInstanceProfile", denied(DenyReason::Mutating)),
        ("DeleteLoginProfile", denied(DenyReason::Mutating)),
        ("DeleteOpenIDConnectProvider", denied(DenyReason::Mutating)),
        ("DeletePolicy", denied(DenyReason::Mutating)),
        ("DeletePolicyVersion", denied(DenyReason::Mutating)),
        ("DeleteRole", denied(DenyReason::Mutating)),
        (
            "DeleteRolePermissionsBoundary",
            denied(DenyReason::Mutating),
        ),
        ("DeleteRolePolicy", denied(DenyReason::Mutating)),
        ("DeleteSAMLProvider", denied(DenyReason::Mutating)),
    ])
}
