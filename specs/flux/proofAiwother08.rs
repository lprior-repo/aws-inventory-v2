#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wother08/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(age_days: i128[@age], lookback_days: i128[@lookback]) -> bool[age >= lookback]))]
pub fn age_threshold_is_proven(age_days: i128, lookback_days: i128) -> bool {
    flux_core::age_reaches_lookback(age_days, lookback_days)
}

#[cfg_attr(flux, flux::sig(fn(cost_cents: i128[@cost], threshold_cents: i128[@threshold]) -> bool[cost >= threshold && cost > 0]))]
pub fn quoted_savings_meet_threshold(cost_cents: i128, threshold_cents: i128) -> bool {
    flux_core::savings_reaches_threshold(cost_cents, threshold_cents)
}

#[cfg_attr(flux, flux::sig(fn(protected: bool[@is_protected]) -> bool[!is_protected]))]
pub fn unprotected_stack_can_be_cleaned(protected: bool) -> bool {
    flux_core::cleanup_is_allowed(protected)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128[@scaled_amount]) -> bool[scaled_amount % 100000000 == 0]))]
pub fn quote_has_exact_cent_precision(amount: i128) -> bool {
    flux_core::scaled_amount_is_exact_cents(amount)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128[@scaled_amount]{0 <= scaled_amount && scaled_amount % 100000000 == 0}) -> i128[scaled_amount / 100000000]))]
pub fn exact_scaled_quote_converts_to_cents(amount: i128) -> i128 {
    flux_core::scaled_amount_to_cents(amount)
}

#[cfg_attr(flux, flux::sig(fn(end_day: i128[@end_day], end_second: i128[@end_second], assessment_day: i128[@assessment_day], assessment_second: i128[@assessment_second]) -> bool[end_day < assessment_day || (end_day == assessment_day && end_second <= assessment_second)]))]
pub fn monthly_interval_does_not_end_in_future(
    end_day: i128,
    end_second: i128,
    assessment_day: i128,
    assessment_second: i128,
) -> bool {
    flux_core::interval_end_not_after_assessment(
        end_day,
        end_second,
        assessment_day,
        assessment_second,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn interval_end_equal_to_assessment_is_accepted() -> bool {
    monthly_interval_does_not_end_in_future(20_789, 0, 20_789, 0)
}
