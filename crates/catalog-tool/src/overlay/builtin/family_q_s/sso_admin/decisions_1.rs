use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListPermissionSetProvisioningStatus",
            "Required selectors InstanceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members PermissionSetsProvisioningStatus, NextToken. Pinned purpose: Lists the status of the permission set provisioning requests for a specified IAM Identity Center instance.",
        ),
        (
            "ListPermissionSetsProvisionedToAccount",
            "Required selectors InstanceArn, AccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members NextToken, PermissionSets. Pinned purpose: Lists all the permission sets that are provisioned to a specified Amazon Web Services account.",
        ),
        (
            "ListRegions",
            "Required selectors InstanceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Regions, NextToken. Pinned purpose: Lists all enabled Regions of an IAM Identity Center instance, including those that are being added or removed. This operation returns Regions with ACTIVE, ADDING, or REMOVING status. The following actions are related to ListRegions : AddRegion Remove",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags that are attached to a specified resource.",
        ),
    ],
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
