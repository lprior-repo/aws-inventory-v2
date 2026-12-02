use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "ResolveCase",
        "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members initialCaseStatus, finalCaseStatus. Pinned request/ownership contract: Resolves a support case. This operation takes a caseId and returns the initial and final state of the case. You must have an Amazon Web Services Business Support+, Amazon Web Services Enterprise Support, or Amazon Web Services Unified Operations plan to use the Amazon Web Services Support API. If you're in an Amazon Web Services Region that doesn't offer one of these Amazon Web Services Support plans, or if you haven't transitioned to one of thes",
    )],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AddAttachmentsToSet",
                "AddCommunicationToCase",
                "CreateCase",
            ],
        ),
        (
            DenyReason::Content,
            &[
                "DescribeAttachment",
                "DescribeCases",
                "DescribeCommunications",
                "GetAttachmentDownloadLink",
                "GetAttachmentUploadLinks",
            ],
        ),
        (
            DenyReason::ReferenceData,
            &["DescribeServices", "DescribeSeverityLevels"],
        ),
    ],
};
