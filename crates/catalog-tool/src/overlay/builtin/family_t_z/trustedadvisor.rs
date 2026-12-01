use super::reviewed;
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "trustedadvisor",
        vec![],
        &[
            (
                DenyReason::Mutating,
                &[
                    "BatchUpdateRecommendationResourceExclusion",
                    "UpdateOrganizationRecommendationLifecycle",
                    "UpdateRecommendationLifecycle",
                ],
            ),
            (DenyReason::ReferenceData, &["ListChecks"]),
        ],
        &[(
            "Recommendation APIs document global results but have regional endpoints; no reviewed account home-region dispatch is available.",
            &[
                "GetOrganizationRecommendation",
                "GetRecommendation",
                "ListOrganizationRecommendationAccounts",
                "ListOrganizationRecommendationResources",
                "ListOrganizationRecommendations",
                "ListRecommendationResources",
                "ListRecommendations",
                "ListRecommendationsForResource",
            ],
        )],
    )
}
