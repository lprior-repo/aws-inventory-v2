//! Flux obligations bound to CloudWatch's production decision kernels.

#[path = "../../crates/assessment/src/waste/wcloudwatch01/flux_core.rs"]
mod flux_core;

const MONEY_SCALE: i128 = 10_000_000_000;
const DEFAULT_THRESHOLD: i128 = 100;

#[cfg_attr(flux, flux::sig(fn(storage_gib: i128{0 <= storage_gib && (rate == 0 || storage_gib <= i128::MAX / rate)}, rate: i128{0 <= rate}) -> bool[flux_core::checked_monthly_cost(storage_gib, rate) == Some(storage_gib * rate)]))]
fn nonnegative_storage_cost_never_underflows(storage_gib: i128, rate: i128) -> bool {
    flux_core::checked_monthly_cost(storage_gib, rate) == Some(storage_gib * rate)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128{0 < threshold && threshold <= i128::MAX / MONEY_SCALE}) -> bool[flux_core::meets_threshold(cost, threshold, MONEY_SCALE) == (cost > 0 && cost >= threshold * MONEY_SCALE)]))]
fn threshold_comparison_in_scaled_units_is_exact(cost: i128, threshold: i128) -> bool {
    flux_core::meets_threshold(cost, threshold, MONEY_SCALE)
        == (cost > 0 && cost >= threshold * MONEY_SCALE)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{0 < threshold && threshold < i128::MAX / MONEY_SCALE}) -> bool[flux_core::meets_threshold(threshold * MONEY_SCALE, threshold, MONEY_SCALE)]))]
fn exact_threshold_is_included(threshold: i128) -> bool {
    flux_core::meets_threshold(threshold * MONEY_SCALE, threshold, MONEY_SCALE)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{0 < threshold && threshold < i128::MAX / MONEY_SCALE}) -> bool[!flux_core::meets_threshold(threshold * MONEY_SCALE - 1, threshold, MONEY_SCALE)]))]
fn one_unit_below_threshold_is_excluded(threshold: i128) -> bool {
    !flux_core::meets_threshold(threshold * MONEY_SCALE - 1, threshold, MONEY_SCALE)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{0 < threshold && threshold < i128::MAX / MONEY_SCALE}) -> bool[flux_core::meets_threshold(threshold * MONEY_SCALE + 1, threshold, MONEY_SCALE)]))]
fn one_unit_above_threshold_is_included(threshold: i128) -> bool {
    flux_core::meets_threshold(threshold * MONEY_SCALE + 1, threshold, MONEY_SCALE)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::meets_threshold(0, DEFAULT_THRESHOLD, MONEY_SCALE)]))]
fn infinite_retention_zero_storage_never_flags() -> bool {
    !flux_core::meets_threshold(0, DEFAULT_THRESHOLD, MONEY_SCALE)
}

#[cfg_attr(flux, flux::sig(fn(retention_days: Option<i128>) -> bool))]
fn missing_retention_is_the_infinite_signal(retention_days: Option<i128>) -> bool {
    flux_core::indefinite_retention(retention_days) == retention_days.is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!flux_core::indefinite_retention(Some(90))]))]
fn finite_retention_is_not_the_infinite_signal() -> bool {
    !flux_core::indefinite_retention(Some(90))
}

#[cfg_attr(flux, flux::sig(fn(days_ago: i128, stale_after_days: i128) -> bool[flux_core::past_stale_threshold(days_ago, stale_after_days) == (days_ago > stale_after_days)]))]
fn stale_signal_is_strictly_older_than_policy(days_ago: i128, stale_after_days: i128) -> bool {
    flux_core::past_stale_threshold(days_ago, stale_after_days)
        == (days_ago > stale_after_days)
}


#[cfg_attr(flux, flux::sig(fn(cost: i128{cost <= 0}, threshold: i128, scale: i128[10_000_000_000]) -> bool[!flux_core::meets_threshold(cost, threshold, scale)]))]
fn nonpositive_cost_never_flags(cost: i128, threshold: i128, scale: i128) -> bool {
    !flux_core::meets_threshold(cost, threshold, scale)
}
