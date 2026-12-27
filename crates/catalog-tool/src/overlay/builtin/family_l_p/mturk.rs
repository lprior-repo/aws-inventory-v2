use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AcceptQualificationRequest,
            AssociateQualificationWithWorker,
            CreateAdditionalAssignmentsForHIT,
            CreateHIT,
            CreateHITType,
            CreateHITWithHITType,
            CreateQualificationType,
            CreateWorkerBlock,
            DeleteHIT,
            DeleteQualificationType,
            DeleteWorkerBlock,
            DisassociateQualificationFromWorker,
            NotifyWorkers,
            RejectAssignment,
            RejectQualificationRequest,
            SendBonus,
            SendTestEventNotification,
            UpdateExpirationForHIT,
            UpdateHITReviewStatus,
            UpdateHITTypeOfHIT,
            UpdateNotificationSettings,
            UpdateQualificationType
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        ops![
            ApproveAssignment,
            GetAccountBalance,
            GetQualificationScore,
            GetQualificationType,
            ListBonusPayments,
            ListQualificationRequests,
            ListQualificationTypes,
            ListReviewPolicyResultsForHIT,
            ListWorkerBlocks,
            ListWorkersWithQualificationType
        ],
        "Worker/assignment/HIT responses contain task questions, answers or worker records; no metadata-only infrastructure enumeration is available.",
    ),
    Group::deny(
        ops![
            GetAssignment,
            GetFileUploadURL,
            GetHIT,
            ListAssignmentsForHIT,
            ListHITs,
            ListHITsForQualificationType,
            ListReviewableHITs
        ],
        DenyReason::Content,
    ),
];

define_overlay!("mturk", GROUPS, &[]);
