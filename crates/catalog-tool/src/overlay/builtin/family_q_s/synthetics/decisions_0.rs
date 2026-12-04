use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "ListTagsForResource",
        "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Displays the tags associated with a canary or group.",
    )],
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
