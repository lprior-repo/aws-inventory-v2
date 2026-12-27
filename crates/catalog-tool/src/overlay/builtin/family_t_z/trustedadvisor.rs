reviewed_service! {
    "trustedadvisor", &[];
    Mutating => "BatchUpdateRecommendationResourceExclusion UpdateOrganizationRecommendationLifecycle UpdateRecommendationLifecycle";
    ReferenceData => "ListChecks";
    Custom("Recommendation APIs document global results but have regional endpoints; no reviewed account home-region dispatch is available.") => "GetOrganizationRecommendation GetRecommendation ListOrganizationRecommendationAccounts ListOrganizationRecommendationResources ListOrganizationRecommendations ListRecommendationResources ListRecommendations ListRecommendationsForResource";
}
