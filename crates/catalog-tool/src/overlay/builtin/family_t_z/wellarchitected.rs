use super::{reviewed, wellarchitected_plans_1};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "wellarchitected",
        vec![
("ListProfiles", wellarchitected_plans_1::list_profiles()?),
(
                "ListReviewTemplates",
                wellarchitected_plans_1::list_review_templates()?,
            ),
("ListWorkloads", wellarchitected_plans_1::list_workloads()?),

        ],
        &[
            (
                DenyReason::Mutating,
                &[
                    "AssociateLenses",
                    "AssociateProfiles",
                    "CreateAgentBasicProfile",
                    "CreateAgentContext",
                    "CreateAgentGoal",
                    "CreateAgentOrganizationalProfile",
                    "CreateAgentOrganizationalReport",
                    "CreateAgentProfile",
                    "CreateLensShare",
                    "CreateLensVersion",
                    "CreateMilestone",
                    "CreateProfile",
                    "CreateProfileShare",
                    "CreateReviewTemplate",
                    "CreateTemplateShare",
                    "CreateWorkload",
                    "CreateWorkloadShare",
                    "DeleteAgentContext",
                    "DeleteAgentGoal",
                    "DeleteAgentOrganizationalReport",
                    "DeleteAgentProfile",
                    "DeleteAgentProfilePolicy",
                    "DeleteAgentRecommendationPolicy",
                    "DeleteLens",
                    "DeleteLensShare",
                    "DeleteProfile",
                    "DeleteProfileShare",
                    "DeleteReviewTemplate",
                    "DeleteTemplateShare",
                    "DeleteWorkload",
                    "DeleteWorkloadShare",
                    "DisassociateLenses",
                    "DisassociateProfiles",
                    "ExportLens",
                    "ImportLens",
                    "PutAgentPreferences",
                    "PutAgentProfilePolicy",
                    "PutAgentRecommendationFeedback",
                    "PutAgentRecommendationPolicy",
                    "SendAgentOrganizationalReportDataToS3",
                    "StartAgentRecommendationGeneration",
                    "TagResource",
                    "UntagResource",
                    "UpdateAgentContext",
                    "UpdateAgentGoal",
                    "UpdateAgentOrganizationalProfile",
                    "UpdateAgentProfile",
                    "UpdateAgentRecommendationStatus",
                    "UpdateAnswer",
                    "UpdateGlobalSettings",
                    "UpdateIntegration",
                    "UpdateLensReview",
                    "UpdateProfile",
                    "UpdateReviewTemplate",
                    "UpdateReviewTemplateAnswer",
                    "UpdateReviewTemplateLensReview",
                    "UpdateShareInvitation",
                    "UpdateWorkload",
                    "UpdateWorkloadShare"
                ],
            ),
            (
                DenyReason::Content,
                &[
                    "GetAgentOrganizationalReport",
                    "GetAgentOrganizationalReportData",
                    "GetProfile",
                    "GetReviewTemplate",
                    "GetWorkload"
                ],
            ),
            (
                DenyReason::ReferenceData,
                &[
                    "GetProfileTemplate"
                ],
            ),
        ],
        &[
            (
                "Missing executable inventory binding for profileArn, id: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "GetAgentContext",
                    "GetAgentGoal"
                ],
            ),
            (
                "Requires a specific agent profile and preference identity not exposed by a reviewed inventory binding.",
                &[
                    "GetAgentPreferences"
                ],
            ),
            (
                "Missing executable inventory binding for profileArn: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "GetAgentProfile",
                    "ListAgentContexts",
                    "ListAgentGoals",
                    "ListAgentRecommendationGenerations",
                    "ListAgentRecommendations"
                ],
            ),
            (
                "Requires a specific agent profile identifier; no reviewed complete profile-policy resource binding is available.",
                &[
                    "GetAgentProfilePolicy"
                ],
            ),
            (
                "Missing executable inventory binding for recommendationArn: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "GetAgentRecommendation",
                    "ListAgentRecommendationItems"
                ],
            ),
            (
                "Missing executable inventory binding for profileArn, generationId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "GetAgentRecommendationGeneration"
                ],
            ),
            (
                "Requires a specific agent profile identifier; no reviewed complete recommendation-policy resource binding is available.",
                &[
                    "GetAgentRecommendationPolicy"
                ],
            ),
            (
                "Missing executable inventory binding for WorkloadId, LensAlias, QuestionId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "GetAnswer"
                ],
            ),
            (
                "Missing executable inventory binding for Format: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "GetConsolidatedReport"
                ],
            ),
            (
                "The documented response is aggregate, reference, operational history, or a singleton without an exact returned resource identity; it is not an executable resource enumeration.",
                &[
                    "GetGlobalSettings",
                    "ListAgentProfiles",
                    "ListLenses",
                    "ListNotifications",
                    "ListProfileNotifications",
                    "ListShareInvitations"
                ],
            ),
            (
                "Missing executable inventory binding for LensAlias: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "GetLens",
                    "GetLensVersionDifference",
                    "ListLensShares"
                ],
            ),
            (
                "Missing executable inventory binding for WorkloadId, LensAlias: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "GetLensReview",
                    "GetLensReviewReport",
                    "ListAnswers",
                    "ListLensReviewImprovements"
                ],
            ),
            (
                "Missing executable inventory binding for WorkloadId, MilestoneNumber: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "GetMilestone"
                ],
            ),
            (
                "Missing executable inventory binding for TemplateArn, LensAlias, QuestionId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "GetReviewTemplateAnswer"
                ],
            ),
            (
                "Missing executable inventory binding for TemplateArn, LensAlias: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "GetReviewTemplateLensReview",
                    "ListReviewTemplateAnswers",
                    "UpgradeReviewTemplateLensReview"
                ],
            ),
            (
                "Organizational report inventory has no reviewed account/organization scope and returns report content references not bound to a complete resource identity.",
                &[
                    "ListAgentOrganizationalReports"
                ],
            ),
            (
                "Missing executable inventory binding for WorkloadId, LensArn, PillarId, QuestionId, ChoiceId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "ListCheckDetails",
                    "ListCheckSummaries"
                ],
            ),
            (
                "Missing executable inventory binding for WorkloadId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "ListLensReviews",
                    "ListMilestones",
                    "ListWorkloadShares"
                ],
            ),
            (
                "Missing executable inventory binding for ProfileArn: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "ListProfileShares"
                ],
            ),
            (
                "Tag-only response omits the resource identity; the runtime does not yet merge bound-parent identity into complete tag-only observations.",
                &[
                    "ListTagsForResource"
                ],
            ),
            (
                "Missing executable inventory binding for TemplateArn: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "ListTemplateShares"
                ],
            ),
            (
                "Missing executable inventory binding for WorkloadId, LensAlias, MilestoneName: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "UpgradeLensReview"
                ],
            ),
            (
                "Missing executable inventory binding for WorkloadId, ProfileArn: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "UpgradeProfileVersion"
                ],
            ),
        ],
    )
}
