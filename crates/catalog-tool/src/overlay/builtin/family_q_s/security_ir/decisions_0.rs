use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "ListTagsForResource",
        "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Returns currently configured tags on a resource.",
    )],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "CancelMembership",
                "CreateCase",
                "CreateCaseComment",
                "CreateMembership",
                "SendFeedback",
                "TagResource",
                "UntagResource",
                "UpdateCase",
                "UpdateCaseComment",
                "UpdateCaseStatus",
                "UpdateMembership",
                "UpdateResolverType",
            ],
        ),
        (
            DenyReason::Content,
            &[
                "GetCase",
                "GetCaseAttachmentDownloadUrl",
                "GetCaseAttachmentUploadUrl",
                "ListCases",
            ],
        ),
    ],
};
