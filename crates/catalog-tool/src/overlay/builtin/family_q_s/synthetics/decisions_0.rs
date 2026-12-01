use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetGroup",
            "Required selectors GroupIdentifier are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Group. Pinned purpose: Returns information about one group. Groups are a global resource, so you can use this operation from any Region.",
        ),
        (
            "ListAssociatedGroups",
            "Required selectors ResourceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Groups, NextToken. Pinned purpose: Returns a list of the groups that the specified canary is associated with. The canary that you specify must be in the current Region.",
        ),
        (
            "ListGroupResources",
            "Required selectors GroupIdentifier are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Resources, NextToken. Pinned purpose: This operation returns a list of the ARNs of the canaries that are associated with the specified group.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Displays the tags associated with a canary or group.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AssociateResource",
                "CreateCanary",
                "CreateGroup",
                "DeleteCanary",
                "DeleteGroup",
                "DisassociateResource",
                "StartCanary",
                "StartCanaryDryRun",
                "StopCanary",
                "TagResource",
                "UntagResource",
                "UpdateCanary",
            ],
        ),
        (
            DenyReason::Content,
            &[
                "DescribeCanaries",
                "DescribeCanariesLastRun",
                "GetCanary",
                "GetCanaryRuns",
            ],
        ),
        (DenyReason::ReferenceData, &["DescribeRuntimeVersions"]),
    ],
};
