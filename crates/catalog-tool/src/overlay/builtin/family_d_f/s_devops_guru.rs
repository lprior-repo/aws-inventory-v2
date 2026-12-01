use super::support::{inventory, key, queried, reviewed_with_model_deferrals, token};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "devops-guru",
        vec![queried(
            inventory(
                "ListNotificationChannels",
                "Channels",
                key(&["Id"])?,
                token("NextToken", "NextToken")?,
            )?,
            &["Id"],
        )?],
        &[super::s_devops_guru_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AddNotificationChannel",
    "DeleteInsight",
    "DescribeAccountOverview",
    "DescribeAnomaly",
    "DescribeInsight",
    "DescribeOrganizationOverview",
    "DescribeOrganizationResourceCollectionHealth",
    "DescribeResourceCollectionHealth",
    "GetResourceCollection",
    "ListAnomaliesForInsight",
    "ListAnomalousLogGroups",
    "ListEvents",
    "ListInsights",
    "ListOrganizationInsights",
    "ListRecommendations",
    "RemoveNotificationChannel",
    "SearchInsights",
    "SearchOrganizationInsights",
    "StartCostEstimation",
    "UpdateResourceCollection",
    "UpdateServiceIntegration",
];
