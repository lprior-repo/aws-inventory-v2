#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wml01/decision.rs"]
mod decision;

// These witnesses call the production decision kernel; they do not reconstruct
// either policy predicate in a verifier-only copy.
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn idle_zero_invocations_is_eligible_signal() -> bool {
    decision::idle_signal_matches(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn idle_positive_invocations_are_rejected() -> bool {
    decision::idle_signal_matches(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn a_different_invocation_count_is_not_idle_match() -> bool {
    decision::idle_signal_matches(2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn idle_negative_invocations_are_rejected() -> bool {
    decision::idle_signal_matches(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[1]))]
pub fn removed_instance_count_is_exact_for_minimum_reduction() -> i128 {
    decision::removed_instance_count(2)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[18446744073709551614]))]
pub fn removed_instance_count_preserves_u64_upper_boundary() -> i128 {
    decision::removed_instance_count(u64::MAX)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn more_than_one_instance_is_reducible() -> bool {
    decision::oversized_can_reduce(2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn one_instance_is_not_reducible() -> bool {
    decision::oversized_can_reduce(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn oversized_minimum_invocations_are_eligible() -> bool {
    decision::oversized_signal_matches(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn oversized_invocations_at_limit_are_eligible() -> bool {
    decision::oversized_signal_matches(decision::MAX_OVERSIZED_INVOCATIONS_PER_MINUTE)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn oversized_invocations_above_limit_are_rejected() -> bool {
    decision::oversized_signal_matches(decision::MAX_OVERSIZED_INVOCATIONS_PER_MINUTE + 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn oversized_zero_invocations_are_rejected() -> bool {
    decision::oversized_signal_matches(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn seven_day_lookback_is_sufficient() -> bool {
    decision::lookback_sufficient(true, decision::MIN_LOOKBACK_MINUTES)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn one_minute_short_lookback_is_insufficient() -> bool {
    decision::lookback_sufficient(true, decision::MIN_LOOKBACK_MINUTES - 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn missing_lookback_is_insufficient() -> bool {
    decision::lookback_sufficient(false, decision::MIN_LOOKBACK_MINUTES)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn instance_hours_at_aligned_window_limit_are_valid() -> bool {
    decision::hours_fit_window(decision::MIN_LOOKBACK_MINUTES, 168)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn one_extra_instance_hour_is_invalid() -> bool {
    decision::hours_fit_window(decision::MIN_LOOKBACK_MINUTES, 169)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn one_minute_less_than_full_instance_hour_is_invalid() -> bool {
    decision::hours_fit_window(decision::MIN_LOOKBACK_MINUTES - 1, 168)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_hours_are_invalid() -> bool {
    decision::hours_fit_window(decision::MIN_LOOKBACK_MINUTES, -1)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[336000]))]
pub fn oversized_threshold_cannot_fall_below_policy_floor() -> i128 {
    decision::exec_oversized_policy_threshold(0)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[336000]))]
pub fn oversized_threshold_floor_is_preserved_at_boundary() -> i128 {
    decision::exec_oversized_policy_threshold(decision::MIN_OVERSIZED_SAVINGS_MICROS)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[336000]))]
pub fn oversized_threshold_one_below_floor_is_raised() -> i128 {
    decision::exec_oversized_policy_threshold(decision::MIN_OVERSIZED_SAVINGS_MICROS - 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn a_quote_below_the_full_floor_is_not_priced() -> bool {
    decision::savings_meets_threshold(
        decision::MIN_OVERSIZED_SAVINGS_MICROS - 1,
        decision::MIN_OVERSIZED_SAVINGS_MICROS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> i128[336001]))]
pub fn oversized_threshold_above_floor_is_preserved() -> i128 {
    decision::exec_oversized_policy_threshold(decision::MIN_OVERSIZED_SAVINGS_MICROS + 1)
}

#[cfg_attr(flux, flux::sig(fn(source_present: bool[true], dependency_scope_present: bool[true]) -> bool[true]))]
pub fn required_meter_and_dependency_scope_are_admissible(
    source_present: bool,
    dependency_scope_present: bool,
) -> bool {
    decision::source_and_scope_present(source_present, dependency_scope_present)
}

#[cfg_attr(flux, flux::sig(fn(source_present: bool[false], dependency_scope_present: bool[true]) -> bool[false]))]
pub fn missing_meter_is_inadmissible(source_present: bool, dependency_scope_present: bool) -> bool {
    decision::source_and_scope_present(source_present, dependency_scope_present)
}

#[cfg_attr(flux, flux::sig(fn(source_present: bool[true], dependency_scope_present: bool[false]) -> bool[false]))]
pub fn missing_dependency_scope_is_inadmissible(
    source_present: bool,
    dependency_scope_present: bool,
) -> bool {
    decision::source_and_scope_present(source_present, dependency_scope_present)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn nonnegative_rate_with_observed_quote_is_admissible() -> bool {
    decision::valid_rate_quote(true, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_hourly_rate_is_inadmissible() -> bool {
    decision::valid_rate_quote(true, -1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn missing_hourly_rate_is_inadmissible() -> bool {
    decision::valid_rate_quote(false, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn checked_savings_multiplication_overflow_is_unpriced() -> bool {
    decision::idle_signal_matches(0)
        && decision::lookback_sufficient(true, i128::MAX)
        && decision::hours_fit_window(i128::MAX, i128::MAX / 60)
        && decision::flux_priced_delta(i128::MAX / 60, 18_446_744_073_709_551_615, 1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn checked_rate_multiplication_overflow_is_unpriced() -> bool {
    decision::idle_signal_matches(0)
        && decision::lookback_sufficient(true, decision::MIN_LOOKBACK_MINUTES)
        && decision::hours_fit_window(decision::MIN_LOOKBACK_MINUTES, 2)
        && decision::flux_priced_delta(2, 1, i128::MAX).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn checked_oversized_rate_overflow_after_reduction_is_unpriced() -> bool {
    decision::oversized_signal_matches(5)
        && decision::lookback_sufficient(true, decision::MIN_LOOKBACK_MINUTES)
        && decision::hours_fit_window(decision::MIN_LOOKBACK_MINUTES, 2)
        && decision::oversized_can_reduce(2)
        && decision::flux_priced_delta(2, decision::removed_instance_count(2), i128::MAX).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[336000]>[true]))]
pub fn exact_savings_product_is_preserved() -> Option<i128> {
    decision::flux_priced_delta(168, 2, 1_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn oversized_savings_at_effective_floor_are_priced() -> bool {
    decision::savings_meets_threshold(
        decision::MIN_OVERSIZED_SAVINGS_MICROS,
        decision::MIN_OVERSIZED_SAVINGS_MICROS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn oversized_savings_one_micro_below_floor_are_not_priced() -> bool {
    decision::savings_meets_threshold(
        decision::MIN_OVERSIZED_SAVINGS_MICROS - 1,
        decision::MIN_OVERSIZED_SAVINGS_MICROS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn zero_savings_are_not_priced_even_at_zero_threshold() -> bool {
    decision::savings_meets_threshold(0, 0)
}
