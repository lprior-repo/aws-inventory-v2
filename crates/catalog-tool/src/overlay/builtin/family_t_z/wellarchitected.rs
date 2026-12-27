use super::{Policy, reviewed, wellarchitected_plans_1};
use crate::overlay::{NameError, ServiceOverlay};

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
                "AssociateLenses AssociateProfiles CreateAgentBasicProfile CreateAgentContext CreateAgentGoal CreateAgentOrganizationalProfile CreateAgentOrganizationalReport CreateAgentProfile CreateLensShare CreateLensVersion CreateMilestone CreateProfile CreateProfileShare CreateReviewTemplate CreateTemplateShare CreateWorkload CreateWorkloadShare DeleteAgentContext DeleteAgentGoal DeleteAgentOrganizationalReport DeleteAgentProfile DeleteAgentProfilePolicy DeleteAgentRecommendationPolicy DeleteLens DeleteLensShare DeleteProfile DeleteProfileShare DeleteReviewTemplate DeleteTemplateShare DeleteWorkload DeleteWorkloadShare DisassociateLenses DisassociateProfiles ExportLens ImportLens PutAgentPreferences PutAgentProfilePolicy PutAgentRecommendationFeedback PutAgentRecommendationPolicy SendAgentOrganizationalReportDataToS3 StartAgentRecommendationGeneration TagResource UntagResource UpdateAgentContext UpdateAgentGoal UpdateAgentOrganizationalProfile UpdateAgentProfile UpdateAgentRecommendationStatus UpdateAnswer UpdateGlobalSettings UpdateIntegration UpdateLensReview UpdateProfile UpdateReviewTemplate UpdateReviewTemplateAnswer UpdateReviewTemplateLensReview UpdateShareInvitation UpdateWorkload UpdateWorkloadShare",
                Policy::Mutating,
            ),
            (
                "GetAgentOrganizationalReport GetAgentOrganizationalReportData GetProfile GetReviewTemplate GetWorkload",
                Policy::Content,
            ),
            ("GetProfileTemplate", Policy::ReferenceData),
            (
                "GetAgentContext GetAgentGoal",
                Policy::Missing("profileArn, id"),
            ),
            (
                "GetAgentPreferences",
                Policy::Custom(
                    "Requires a specific agent profile and preference identity not exposed by a reviewed inventory binding.",
                ),
            ),
            (
                "GetAgentProfile ListAgentContexts ListAgentGoals ListAgentRecommendationGenerations ListAgentRecommendations",
                Policy::Missing("profileArn"),
            ),
            (
                "GetAgentProfilePolicy",
                Policy::Custom(
                    "Requires a specific agent profile identifier; no reviewed complete profile-policy resource binding is available.",
                ),
            ),
            (
                "GetAgentRecommendation ListAgentRecommendationItems",
                Policy::Missing("recommendationArn"),
            ),
            (
                "GetAgentRecommendationGeneration",
                Policy::Missing("profileArn, generationId"),
            ),
            (
                "GetAgentRecommendationPolicy",
                Policy::Custom(
                    "Requires a specific agent profile identifier; no reviewed complete recommendation-policy resource binding is available.",
                ),
            ),
            (
                "GetAnswer",
                Policy::Missing("WorkloadId, LensAlias, QuestionId"),
            ),
            ("GetConsolidatedReport", Policy::Missing("Format")),
            (
                "GetGlobalSettings ListAgentProfiles ListLenses ListNotifications ListProfileNotifications ListShareInvitations",
                Policy::Aggregate,
            ),
            (
                "GetLens GetLensVersionDifference ListLensShares",
                Policy::Missing("LensAlias"),
            ),
            (
                "GetLensReview GetLensReviewReport ListAnswers ListLensReviewImprovements",
                Policy::Missing("WorkloadId, LensAlias"),
            ),
            (
                "GetMilestone",
                Policy::Missing("WorkloadId, MilestoneNumber"),
            ),
            (
                "GetReviewTemplateAnswer",
                Policy::Missing("TemplateArn, LensAlias, QuestionId"),
            ),
            (
                "GetReviewTemplateLensReview ListReviewTemplateAnswers UpgradeReviewTemplateLensReview",
                Policy::Missing("TemplateArn, LensAlias"),
            ),
            (
                "ListAgentOrganizationalReports",
                Policy::Custom(
                    "Organizational report inventory has no reviewed account/organization scope and returns report content references not bound to a complete resource identity.",
                ),
            ),
            (
                "ListCheckDetails ListCheckSummaries",
                Policy::Missing("WorkloadId, LensArn, PillarId, QuestionId, ChoiceId"),
            ),
            (
                "ListLensReviews ListMilestones ListWorkloadShares",
                Policy::Missing("WorkloadId"),
            ),
            ("ListProfileShares", Policy::Missing("ProfileArn")),
            ("ListTagsForResource", Policy::TagOnly),
            ("ListTemplateShares", Policy::Missing("TemplateArn")),
            (
                "UpgradeLensReview",
                Policy::Missing("WorkloadId, LensAlias, MilestoneName"),
            ),
            (
                "UpgradeProfileVersion",
                Policy::Missing("WorkloadId, ProfileArn"),
            ),
        ],
    )
}
