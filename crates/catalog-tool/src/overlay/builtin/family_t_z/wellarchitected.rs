use super::rows::{FixedSpec, NEXT, Row};

const ROWS: &[Row] = plans! {
    ListProfiles => "ProfileSummaries", Arn("ProfileArn"),
        &["ProfileArn", "ProfileVersion", "ProfileName", "ProfileDescription", "Owner"], tokens: NEXT,
        page_size: Some(50), fixed: Some(FixedSpec::String("ProfileOwnerType", "SELF"));
    ListReviewTemplates => "ReviewTemplates", Arn("TemplateArn"),
        &["Description", "Owner", "TemplateArn", "TemplateName", "UpdateStatus"], tokens: NEXT,
        page_size: Some(50);
    ListWorkloads => "WorkloadSummaries", Arn("WorkloadArn"),
        &["WorkloadId", "WorkloadArn", "WorkloadName", "Owner", "ImprovementStatus"], tokens: NEXT,
        page_size: Some(50);
};

reviewed_service! {
    "wellarchitected", ROWS;
    Mutating => "AssociateLenses AssociateProfiles CreateAgentBasicProfile CreateAgentContext CreateAgentGoal CreateAgentOrganizationalProfile CreateAgentOrganizationalReport CreateAgentProfile CreateLensShare CreateLensVersion CreateMilestone CreateProfile CreateProfileShare CreateReviewTemplate CreateTemplateShare CreateWorkload CreateWorkloadShare DeleteAgentContext DeleteAgentGoal DeleteAgentOrganizationalReport DeleteAgentProfile DeleteAgentProfilePolicy DeleteAgentRecommendationPolicy DeleteLens DeleteLensShare DeleteProfile DeleteProfileShare DeleteReviewTemplate DeleteTemplateShare DeleteWorkload DeleteWorkloadShare DisassociateLenses DisassociateProfiles ExportLens ImportLens PutAgentPreferences PutAgentProfilePolicy PutAgentRecommendationFeedback PutAgentRecommendationPolicy SendAgentOrganizationalReportDataToS3 StartAgentRecommendationGeneration TagResource UntagResource UpdateAgentContext UpdateAgentGoal UpdateAgentOrganizationalProfile UpdateAgentProfile UpdateAgentRecommendationStatus UpdateAnswer UpdateGlobalSettings UpdateIntegration UpdateLensReview UpdateProfile UpdateReviewTemplate UpdateReviewTemplateAnswer UpdateReviewTemplateLensReview UpdateShareInvitation UpdateWorkload UpdateWorkloadShare";
    Content => "GetAgentOrganizationalReport GetAgentOrganizationalReportData GetProfile GetReviewTemplate GetWorkload";
    ReferenceData => "GetProfileTemplate";
    Missing("profileArn, id") => "GetAgentContext GetAgentGoal";
    Custom("Requires a specific agent profile and preference identity not exposed by a reviewed inventory binding.") => "GetAgentPreferences";
    Missing("profileArn") => "GetAgentProfile ListAgentContexts ListAgentGoals ListAgentRecommendationGenerations ListAgentRecommendations";
    Custom("Requires a specific agent profile identifier; no reviewed complete profile-policy resource binding is available.") => "GetAgentProfilePolicy";
    Missing("recommendationArn") => "GetAgentRecommendation ListAgentRecommendationItems";
    Missing("profileArn, generationId") => "GetAgentRecommendationGeneration";
    Custom("Requires a specific agent profile identifier; no reviewed complete recommendation-policy resource binding is available.") => "GetAgentRecommendationPolicy";
    Missing("WorkloadId, LensAlias, QuestionId") => "GetAnswer";
    Missing("Format") => "GetConsolidatedReport";
    Aggregate => "GetGlobalSettings ListAgentProfiles ListLenses ListNotifications ListProfileNotifications ListShareInvitations";
    Missing("LensAlias") => "GetLens GetLensVersionDifference ListLensShares";
    Missing("WorkloadId, LensAlias") => "GetLensReview GetLensReviewReport ListAnswers ListLensReviewImprovements";
    Missing("WorkloadId, MilestoneNumber") => "GetMilestone";
    Missing("TemplateArn, LensAlias, QuestionId") => "GetReviewTemplateAnswer";
    Missing("TemplateArn, LensAlias") => "GetReviewTemplateLensReview ListReviewTemplateAnswers UpgradeReviewTemplateLensReview";
    Custom("Organizational report inventory has no reviewed account/organization scope and returns report content references not bound to a complete resource identity.") => "ListAgentOrganizationalReports";
    Missing("WorkloadId, LensArn, PillarId, QuestionId, ChoiceId") => "ListCheckDetails ListCheckSummaries";
    Missing("WorkloadId") => "ListLensReviews ListMilestones ListWorkloadShares";
    Missing("ProfileArn") => "ListProfileShares";
    TagOnly => "ListTagsForResource";
    Missing("TemplateArn") => "ListTemplateShares";
    Missing("WorkloadId, LensAlias, MilestoneName") => "UpgradeLensReview";
    Missing("WorkloadId, ProfileArn") => "UpgradeProfileVersion";
}
