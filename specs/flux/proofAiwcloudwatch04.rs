//! Flux contracts cover the same deployed pure decision kernels used by CloudWatch policy.

#[path = "../../crates/assessment/src/waste/wcloudwatch04/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(days: i128, lookback: i128) -> bool[days > lookback]))]
pub fn dormant_dashboard_exact_and_adjacent(days: i128, lookback: i128) -> bool {
    flux_core::dashboard_is_dormant(days, lookback)
}

#[cfg_attr(flux, flux::sig(fn(days: i128, lookback: i128) -> bool[days > lookback]))]
pub fn unused_stream_exact_and_adjacent(days: i128, lookback: i128) -> bool {
    flux_core::stream_is_dormant(days, lookback)
}

#[cfg_attr(flux, flux::sig(fn(observed: bool, days: i128, lookback: i128) -> bool[observed && days >= 0 && lookback > 0]))]
pub fn age_input_gate_covers_missing_and_invalid_values(
    observed: bool,
    days: i128,
    lookback: i128,
) -> bool {
    flux_core::age_input_is_admissible(observed, days, lookback)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn missing_dashboard_observation_is_rejected() -> bool {
    flux_core::age_input_is_admissible(false, 0, 90)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_dashboard_observation_is_rejected() -> bool {
    flux_core::age_input_is_admissible(true, -1, 90)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn nonpositive_dashboard_lookback_is_rejected() -> bool {
    flux_core::age_input_is_admissible(true, 91, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn missing_stream_delivery_observation_is_rejected() -> bool {
    flux_core::age_input_is_admissible(false, 0, 7)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_stream_delivery_observation_is_rejected() -> bool {
    flux_core::age_input_is_admissible(true, -1, 7)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn nonpositive_stream_lookback_is_rejected() -> bool {
    flux_core::age_input_is_admissible(true, 8, 0)
}

#[cfg_attr(flux, flux::sig(fn(records_known: bool, records: i128) -> bool[records_known && records >= 0]))]
pub fn record_quantity_gate_covers_missing_and_negative(
    records_known: bool,
    records: i128,
) -> bool {
    flux_core::record_quantity_is_admissible(records_known, records)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn missing_stream_quantity_is_rejected() -> bool {
    flux_core::record_quantity_is_admissible(false, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_stream_quantity_is_rejected() -> bool {
    flux_core::record_quantity_is_admissible(true, -1)
}

#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128) -> bool[scaled_amount >= 0 && scaled_amount % 10 == 0]))]
pub fn offer_price_amount_is_admissible(scaled_amount: i128) -> bool {
    flux_core::offer_amount_is_admissible(scaled_amount)
}

#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128{scaled_amount >= 0 && scaled_amount % 10 == 0}) -> i128[scaled_amount / 10]))]
pub fn offer_rate_units_convert_to_monthly_records(scaled_amount: i128) -> i128 {
    flux_core::monthly_rate_from_offer_amount(scaled_amount)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_offer_amount_is_rejected() -> bool {
    flux_core::offer_amount_is_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn(records: i128{records >= 0}) -> i128[records / 1000 + if records % 1000 > 0 { 1 } else { 0 }]))]
pub fn proven_records_round_up_to_whole_thousands(records: i128) -> i128 {
    flux_core::monthly_record_units(records)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold]))]
pub fn stream_threshold_is_inclusive_but_requires_positive_cost(
    cost: i128,
    threshold: i128,
) -> bool {
    flux_core::stream_threshold_met(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn dashboard_at_lookback_is_active() -> bool {
    flux_core::dashboard_is_dormant(90, 90)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn dashboard_one_day_past_lookback_is_dormant() -> bool {
    flux_core::dashboard_is_dormant(91, 90)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn dashboard_one_day_before_lookback_is_active() -> bool {
    flux_core::dashboard_is_dormant(89, 90)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn stream_at_lookback_is_active() -> bool {
    flux_core::stream_is_dormant(7, 7)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn stream_one_day_past_lookback_is_dormant() -> bool {
    flux_core::stream_is_dormant(8, 7)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn stream_one_day_before_lookback_is_active() -> bool {
    flux_core::stream_is_dormant(6, 7)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[0]))]
pub fn zero_records_need_no_thousands() -> i128 {
    flux_core::monthly_record_units(0)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[1]))]
pub fn one_record_rounds_up_to_one_thousand() -> i128 {
    flux_core::monthly_record_units(1)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[1]))]
pub fn exact_thousand_records_use_one_unit() -> i128 {
    flux_core::monthly_record_units(1000)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[2]))]
pub fn one_record_over_thousand_rounds_up() -> i128 {
    flux_core::monthly_record_units(1001)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exact_positive_threshold_is_included() -> bool {
    flux_core::stream_threshold_met(100, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn repository_offer_rate_converts_to_derived_threshold_cost() -> bool {
    let offer_scaled_usd_per_update = 30_000_000i128;
    let admissible = flux_core::offer_amount_is_admissible(offer_scaled_usd_per_update);
    let monthly_rate_per_thousand =
        flux_core::monthly_rate_from_offer_amount(offer_scaled_usd_per_update);
    let monthly_cost = flux_core::monthly_record_units(34_000) * monthly_rate_per_thousand;
    let below_cost = flux_core::monthly_record_units(33_000) * monthly_rate_per_thousand;
    let above_cost = flux_core::monthly_record_units(35_000) * monthly_rate_per_thousand;
    admissible
        && monthly_rate_per_thousand == 3_000_000
        && flux_core::monthly_record_units(34_000) == 34
        && monthly_cost == 102_000_000
        && below_cost == 99_000_000
        && above_cost == 105_000_000
        && flux_core::stream_threshold_met(monthly_cost, 102_000_000)
        && !flux_core::stream_threshold_met(below_cost, 102_000_000)
        && flux_core::stream_threshold_met(above_cost, 102_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn one_below_positive_threshold_is_excluded() -> bool {
    flux_core::stream_threshold_met(99, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn zero_cost_never_claims_savings() -> bool {
    flux_core::stream_threshold_met(0, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_cost_never_claims_savings() -> bool {
    flux_core::stream_threshold_met(-1, 100)
}
