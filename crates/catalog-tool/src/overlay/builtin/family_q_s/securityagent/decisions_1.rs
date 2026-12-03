use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[(
        DenyReason::Mutating,
        &[
            "StartCodeRemediation",
            "StartCodeReviewJob",
            "StartPentestJob",
            "StartThreatModelJob",
            "StopCodeReviewJob",
            "StopPentestJob",
            "StopThreatModelJob",
            "TagResource",
            "UntagResource",
            "UpdateAgentSpace",
            "UpdateApplication",
            "UpdateCodeReview",
            "UpdateFinding",
            "UpdateIntegratedResources",
            "UpdateIntegration",
            "UpdatePentest",
            "UpdatePrivateConnectionCertificate",
            "UpdateSecurityRequirementPack",
            "UpdateTargetDomain",
            "UpdateThreat",
            "UpdateThreatModel",
            "ResumePentestJob",
        ],
    )],
};
