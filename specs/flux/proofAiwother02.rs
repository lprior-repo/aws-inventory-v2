//! Flux contracts exercise arithmetic kernels called by both production IDs.

#[path = "../../crates/assessment/src/waste/wother02/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn opensearch_exact_deployment_bound_is_admissible() -> bool {
    flux_core::measurement_quantity_admissible(5, 5)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn opensearch_one_over_deployment_bound_is_rejected() -> bool {
    flux_core::measurement_quantity_admissible(6, 5)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn efs_exact_deployment_bound_is_admissible() -> bool {
    flux_core::measurement_quantity_admissible(64, 64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn efs_one_over_deployment_bound_is_rejected() -> bool {
    flux_core::measurement_quantity_admissible(65, 64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_opensearch_quantity_is_rejected() -> bool {
    flux_core::measurement_quantity_admissible(-1, 5)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_efs_quantity_is_rejected() -> bool {
    flux_core::measurement_quantity_admissible(-1, 64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_opensearch_savings_threshold_is_inclusive() -> bool {
    flux_core::positive_cost_meets_threshold(4 * 58_400_000, 4 * 58_400_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn opensearch_cost_one_below_threshold_is_rejected() -> bool {
    flux_core::positive_cost_meets_threshold(4 * 58_400_000 - 1, 4 * 58_400_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn opensearch_cost_at_threshold_minus_one_is_accepted() -> bool {
    flux_core::positive_cost_meets_threshold(4 * 58_400_000, 4 * 58_400_000 - 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_efs_savings_threshold_is_inclusive() -> bool {
    flux_core::positive_cost_meets_threshold(40 * 3_000_000, 40 * 3_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn efs_cost_one_below_threshold_is_rejected() -> bool {
    flux_core::positive_cost_meets_threshold(40 * 3_000_000 - 1, 40 * 3_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn efs_cost_at_threshold_minus_one_is_accepted() -> bool {
    flux_core::positive_cost_meets_threshold(40 * 3_000_000, 40 * 3_000_000 - 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_opensearch_savings_is_not_a_claim() -> bool {
    flux_core::positive_cost_meets_threshold(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_efs_savings_is_not_a_claim() -> bool {
    flux_core::positive_cost_meets_threshold(0, 0)
}

#[cfg_attr(
    flux,
    flux::sig(fn() -> bool[true])
)]
fn opensearch_quote_uses_730_hours_scaled_exactly() -> bool {
    flux_core::quote_usage_quantity_matches(true, false, 730 * 10_000_000_000)
}

#[cfg_attr(
    flux,
    flux::sig(fn() -> bool[true])
)]
fn efs_quote_uses_one_throughput_month_scaled_exactly() -> bool {
    flux_core::quote_usage_quantity_matches(false, true, 10_000_000_000)
}

#[cfg_attr(
    flux,
    flux::sig(fn() -> bool[false])
)]
fn opensearch_quote_rejects_one_scaled_unit_below_730_hours() -> bool {
    flux_core::quote_usage_quantity_matches(true, false, 7_300_000_000_000 - 1)
}

#[cfg_attr(
    flux,
    flux::sig(fn() -> bool[false])
)]
fn opensearch_quote_rejects_one_scaled_unit_above_730_hours() -> bool {
    flux_core::quote_usage_quantity_matches(true, false, 7_300_000_000_000 + 1)
}

#[cfg_attr(
    flux,
    flux::sig(fn() -> bool[false])
)]
fn efs_quote_rejects_one_scaled_unit_below_month() -> bool {
    flux_core::quote_usage_quantity_matches(false, true, 10_000_000_000 - 1)
}

#[cfg_attr(
    flux,
    flux::sig(fn() -> bool[false])
)]
fn efs_quote_rejects_one_scaled_unit_above_month() -> bool {
    flux_core::quote_usage_quantity_matches(false, true, 10_000_000_000 + 1)
}

#[cfg_attr(
    flux,
    flux::sig(fn() -> bool[false])
)]
fn cross_policy_quote_unit_is_rejected() -> bool {
    flux_core::quote_usage_quantity_matches(true, false, 10_000_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_minimum_lookback_is_admissible_for_opensearch() -> bool {
    flux_core::lookback_is_sufficient(30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn one_day_below_minimum_lookback_is_inadmissible_for_opensearch() -> bool {
    flux_core::lookback_is_sufficient(29, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_minimum_lookback_is_admissible_for_efs() -> bool {
    flux_core::lookback_is_sufficient(30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn one_day_below_minimum_lookback_is_inadmissible_for_efs() -> bool {
    flux_core::lookback_is_sufficient(29, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn opensearch_unexcluded_measurement_is_admissible() -> bool {
    flux_core::measurement_exclusions_admissible(false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn opensearch_excluded_measurement_is_rejected() -> bool {
    flux_core::measurement_exclusions_admissible(true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn efs_unexcluded_measurement_is_admissible() -> bool {
    flux_core::measurement_exclusions_admissible(false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn efs_excluded_measurement_is_rejected() -> bool {
    flux_core::measurement_exclusions_admissible(true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_usd_micros_price_is_admissible() -> bool {
    flux_core::scaled_amount_has_exact_micros(125_670_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn fractional_micros_usd_price_is_rejected() -> bool {
    flux_core::scaled_amount_has_exact_micros(125_670_001)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_usd_price_is_rejected() -> bool {
    flux_core::scaled_amount_has_exact_micros(-10_000)
}

#[cfg_attr(
    flux,
    flux::sig(fn() -> i128[12_567])
)]
fn exact_scaled_usd_price_converts_to_micros() -> i128 {
    flux_core::exact_micros_from_scaled_amount(125_670_000)
}
