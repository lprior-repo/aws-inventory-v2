use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "trustedadvisor",
        Vec::new(),
        &[
            (
                "BatchUpdateRecommendationResourceExclusion UpdateOrganizationRecommendationLifecycle UpdateRecommendationLifecycle",
                Policy::Mutating,
            ),
            ("ListChecks", Policy::ReferenceData),
            (
                "GetOrganizationRecommendation GetRecommendation ListOrganizationRecommendationAccounts ListOrganizationRecommendationResources ListOrganizationRecommendations ListRecommendationResources ListRecommendations ListRecommendationsForResource",
                Policy::Custom(
                    "Recommendation APIs document global results but have regional endpoints; no reviewed account home-region dispatch is available.",
                ),
            ),
        ],
    )
}
