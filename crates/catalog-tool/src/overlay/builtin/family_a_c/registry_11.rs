use super::support::{NameError, ServiceOverlay, reviewed_service};
use super::{
    controltower_0, cost_and_usage_report_service_0, cost_explorer_0, cost_optimization_hub_0,
    customer_profiles_0,
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        reviewed_service(
            "controltower",
            &[controltower_0::part_0],
            &[controltower_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "cost-and-usage-report-service",
            &[cost_and_usage_report_service_0::part_0],
            &[cost_and_usage_report_service_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "cost-explorer",
            &[
                cost_explorer_0::part_0,
                cost_explorer_0::part_1,
                cost_explorer_0::part_2,
            ],
            &[],
            &[],
        )?,
        reviewed_service(
            "cost-optimization-hub",
            &[cost_optimization_hub_0::part_0],
            &[],
            &[],
        )?,
        reviewed_service(
            "customer-profiles",
            &[
                customer_profiles_0::part_1,
                customer_profiles_0::part_2,
                customer_profiles_0::part_3,
            ],
            &[customer_profiles_0::REVIEWS],
            customer_profiles_0::MODEL_DEFERRALS,
        )?,
    ])
}
