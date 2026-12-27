use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AcceptQualificationRequest",
            "AssociateQualificationWithWorker",
            "CreateAdditionalAssignmentsForHIT",
            "CreateHIT",
            "CreateHITType",
            "CreateHITWithHITType",
            "CreateQualificationType",
            "CreateWorkerBlock",
            "DeleteHIT",
            "DeleteQualificationType",
            "DeleteWorkerBlock",
            "DisassociateQualificationFromWorker",
            "NotifyWorkers",
            "RejectAssignment",
            "RejectQualificationRequest",
            "SendBonus",
            "SendTestEventNotification",
            "UpdateExpirationForHIT",
            "UpdateHITReviewStatus",
            "UpdateHITTypeOfHIT",
            "UpdateNotificationSettings",
            "UpdateQualificationType",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "ApproveAssignment",
            "GetAccountBalance",
            "GetQualificationScore",
            "GetQualificationType",
            "ListBonusPayments",
            "ListQualificationRequests",
            "ListQualificationTypes",
            "ListReviewPolicyResultsForHIT",
            "ListWorkerBlocks",
            "ListWorkersWithQualificationType",
        ],
        "Worker/assignment/HIT responses contain task questions, answers or worker records; no metadata-only infrastructure enumeration is available.",
    ),
    Group::deny(
        &[
            "GetAssignment",
            "GetFileUploadURL",
            "GetHIT",
            "ListAssignmentsForHIT",
            "ListHITs",
            "ListHITsForQualificationType",
            "ListReviewableHITs",
        ],
        DenyReason::Content,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mturk", GROUPS, &[])
}
