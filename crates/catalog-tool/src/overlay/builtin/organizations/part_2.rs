use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteOrganizationalUnit",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DeletePolicy", lowering::denied(DenyReason::Mutating)),
        (
            "DeleteResourcePolicy",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "DeregisterDelegatedAdministrator",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DetachPolicy", lowering::denied(DenyReason::Mutating)),
        (
            "DisableAWSServiceAccess",
            lowering::denied(DenyReason::Mutating),
        ),
        ("DisablePolicyType", lowering::denied(DenyReason::Mutating)),
        (
            "EnableAWSServiceAccess",
            lowering::denied(DenyReason::Mutating),
        ),
        ("EnableAllFeatures", lowering::denied(DenyReason::Mutating)),
        ("EnablePolicyType", lowering::denied(DenyReason::Mutating)),
        (
            "InviteAccountToOrganization",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "InviteOrganizationToTransferResponsibility",
            lowering::denied(DenyReason::Mutating),
        ),
        ("LeaveOrganization", lowering::denied(DenyReason::Mutating)),
        ("MoveAccount", lowering::denied(DenyReason::Mutating)),
        ("PutResourcePolicy", lowering::denied(DenyReason::Mutating)),
        (
            "RegisterDelegatedAdministrator",
            lowering::denied(DenyReason::Mutating),
        ),
        (
            "RemoveAccountFromOrganization",
            lowering::denied(DenyReason::Mutating),
        ),
        ("TagResource", lowering::denied(DenyReason::Mutating)),
        (
            "TerminateResponsibilityTransfer",
            lowering::denied(DenyReason::Mutating),
        ),
        ("UntagResource", lowering::denied(DenyReason::Mutating)),
    ])
}
