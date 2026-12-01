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
            "GetTagSyncTask",
            "Required selectors TaskArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members GroupArn, GroupName, TaskArn, TagKey, TagValue, ResourceQuery, RoleArn, Status, ErrorMessage, CreatedAt. Pinned purpose: Returns information about a specified tag-sync task. Minimum permissions To run this command, you must have the following permissions: resource-groups:GetTagSyncTask on the application group",
        ),
        (
            "GetTags",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: Arn. Pinned purpose: Returns a list of tags that are associated with a resource group, specified by an Amazon resource name (ARN). Minimum permissions To run this command, you must have the following permissions: resource-groups:GetTags",
        ),
        (
            "ListGroupResources",
            "Heterogeneous group member ARNs need dynamic canonical kind dispatch; no single static resource kind can represent the memberships without an explicit parent-group association identity.",
        ),
        (
            "ListGroupingStatuses",
            "Required selectors Group are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Group, GroupingStatuses, NextToken. Pinned purpose: Returns the status of the last grouping or ungrouping action for each resource in the specified application group.",
        ),
        (
            "SearchResources",
            "Required selectors ResourceQuery are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ResourceIdentifiers, NextToken, QueryErrors. Pinned purpose: Returns a list of Amazon Web Services resource identifiers that matches the specified query. The query uses the same format as a resource query in a CreateGroup or UpdateGroupQuery operation. Minimum permissions To run this command, you must have the",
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
