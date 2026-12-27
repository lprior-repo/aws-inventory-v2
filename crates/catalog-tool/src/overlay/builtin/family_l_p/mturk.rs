use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AcceptQualificationRequest, AssociateQualificationWithWorker,
        CreateAdditionalAssignmentsForHIT, CreateHIT, CreateHITType, CreateHITWithHITType,
        CreateQualificationType, CreateWorkerBlock, DeleteHIT, DeleteQualificationType,
        DeleteWorkerBlock, DisassociateQualificationFromWorker, NotifyWorkers, RejectAssignment,
        RejectQualificationRequest, SendBonus, SendTestEventNotification, UpdateExpirationForHIT,
        UpdateHITReviewStatus, UpdateHITTypeOfHIT, UpdateNotificationSettings,
        UpdateQualificationType,
    ],
    defer("Worker/assignment/HIT responses contain task questions, answers or worker records; no metadata-only infrastructure enumeration is available.") => [
        ApproveAssignment, GetAccountBalance, GetQualificationScore, GetQualificationType,
        ListBonusPayments, ListQualificationRequests, ListQualificationTypes,
        ListReviewPolicyResultsForHIT, ListWorkerBlocks, ListWorkersWithQualificationType,
    ],
    deny(DenyReason::Content) => [
        GetAssignment, GetFileUploadURL, GetHIT, ListAssignmentsForHIT, ListHITs,
        ListHITsForQualificationType, ListReviewableHITs,
    ],
};

define_overlay!("mturk", GROUPS, &[]);
