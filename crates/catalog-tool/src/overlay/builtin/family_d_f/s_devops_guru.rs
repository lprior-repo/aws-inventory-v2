use super::support::{inventory_rows, kkey, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "devops-guru",
        inventory_rows! {
            "ListNotificationChannels" => listed("Channels", kkey(&["Id"]), tok2("NextToken", "NextToken"),
                &["Id"]),
        }?,
        &[super::s_devops_guru_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    AddNotificationChannel, DeleteInsight, DescribeAccountOverview, DescribeAnomaly,
    DescribeInsight, DescribeOrganizationOverview, DescribeOrganizationResourceCollectionHealth,
    DescribeResourceCollectionHealth, GetResourceCollection, ListAnomaliesForInsight,
    ListAnomalousLogGroups, ListEvents, ListInsights, ListOrganizationInsights, ListRecommendations,
    RemoveNotificationChannel, SearchInsights, SearchOrganizationInsights, StartCostEstimation,
    UpdateResourceCollection, UpdateServiceIntegration,
}
