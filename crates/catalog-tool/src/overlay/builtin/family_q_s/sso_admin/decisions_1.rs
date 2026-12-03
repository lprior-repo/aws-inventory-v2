use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "ListPermissionSetsProvisionedToAccount",
        "Required AccountId has no callable in-service parent: account IDs come from Organizations, not an sso-admin list op, so no owned parent binding exists.",
    )],
    denied: &[(
        DenyReason::Mutating,
        &[
            "ProvisionPermissionSet",
            "PutApplicationAccessScope",
            "PutApplicationAssignmentConfiguration",
            "PutApplicationAuthenticationMethod",
            "PutApplicationGrant",
            "PutApplicationSessionConfiguration",
            "PutInlinePolicyToPermissionSet",
            "PutPermissionsBoundaryToPermissionSet",
            "RemoveRegion",
            "TagResource",
            "UntagResource",
            "UpdateApplication",
            "UpdateInstance",
            "UpdateInstanceAccessControlAttributeConfiguration",
            "UpdatePermissionSet",
            "UpdateTrustedTokenIssuer",
        ],
    )],
};
