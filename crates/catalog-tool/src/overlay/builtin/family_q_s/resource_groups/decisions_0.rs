use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetAccountSettings",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AccountSettings. Pinned request/ownership contract: Retrieves the current status of optional features in Resource Groups.",
        ),
        (
            "GetGroup",
            "Requires one of Group (ARN/name) or deprecated GroupName despite neither being a Smithy required member; unrestricted empty request is invalid. ListGroups supplies the complete root.",
        ),
        (
            "GetGroupConfiguration",
            "Group selects a single resource group and is optional only in Smithy, not a complete root selector. Group-configuration detail needs a reviewed parent ARN binding.",
        ),
        (
            "GetGroupQuery",
            "Returns the group query expression, not resource metadata. A Group selector is semantically required despite optional modeling.",
        ),
        (
            "GetTags",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: Arn. Pinned purpose: Returns a list of tags that are associated with a resource group, specified by an Amazon resource name (ARN). Minimum permissions To run this command, you must have the following permissions: resource-groups:GetTags",
        ),
        (
            "ListGroupResources",
            "Heterogeneous group member ARNs need dynamic canonical kind dispatch; no single static resource kind can represent the memberships without an explicit parent-group association identity.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "CancelTagSyncTask",
            "CreateGroup",
            "DeleteGroup",
            "GroupResources",
            "PutGroupConfiguration",
            "StartTagSyncTask",
            "Tag",
            "UngroupResources",
            "Untag",
            "UpdateAccountSettings",
            "UpdateGroup",
            "UpdateGroupQuery",
        ],
    )],
};
