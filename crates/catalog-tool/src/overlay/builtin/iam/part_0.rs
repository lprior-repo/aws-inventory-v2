use super::super::lowering::denied;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("AcceptDelegationRequest", denied(DenyReason::Mutating)),
        ("AcquireRole", denied(DenyReason::Mutating)),
        (
            "AddClientIDToOpenIDConnectProvider",
            denied(DenyReason::Mutating),
        ),
        ("AddRoleToInstanceProfile", denied(DenyReason::Mutating)),
        ("AddUserToGroup", denied(DenyReason::Mutating)),
        ("AssociateDelegationRequest", denied(DenyReason::Mutating)),
        ("AttachGroupPolicy", denied(DenyReason::Mutating)),
        ("AttachRolePolicy", denied(DenyReason::Mutating)),
        ("AttachUserPolicy", denied(DenyReason::Mutating)),
        ("ChangePassword", denied(DenyReason::Mutating)),
        ("CreateAccessKey", denied(DenyReason::Mutating)),
        ("CreateAccountAlias", denied(DenyReason::Mutating)),
        ("CreateDelegationRequest", denied(DenyReason::Mutating)),
        ("CreateGroup", denied(DenyReason::Mutating)),
        ("CreateInstanceProfile", denied(DenyReason::Mutating)),
        ("CreateLoginProfile", denied(DenyReason::Mutating)),
        ("CreateOpenIDConnectProvider", denied(DenyReason::Mutating)),
        ("CreatePolicy", denied(DenyReason::Mutating)),
        ("CreatePolicyVersion", denied(DenyReason::Mutating)),
        ("CreateRole", denied(DenyReason::Mutating)),
    ])
}
