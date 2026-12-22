#[path = "../../crates/assessment/src/waste/wcloudwatch01/flux_core.rs"]
mod flux_core;

const MONEY_SCALE: i128 = 10_000_000_000;
const DEFAULT_THRESHOLD: i128 = 100;

#[cfg_attr(flux, flux::sig(fn(storage_gib: i128{0 <= storage_gib && (rate == 0 || storage_gib <= i128::MAX / rate)}, rate: i128{0 <= rate}) -> bool{result: result == (rate == 0 || storage_gib <= i128::MAX / rate)}))]
fn nonnegative_storage_cost_never_underflows(storage_gib: i128, rate: i128) -> bool {
    rate == 0 || storage_gib <= i128::MAX / rate
}

#[cfg_attr(flux, flux::sig(fn(cost: i128{cost > 0}, threshold: i128{0 < threshold && threshold <= i128::MAX / MONEY_SCALE}) -> bool{result: result == (cost / MONEY_SCALE >= threshold)}))]
fn threshold_comparison_in_scaled_units_is_exact(cost: i128, threshold: i128) -> bool {
    flux_core::meets_threshold(cost, threshold, MONEY_SCALE)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{0 < threshold && threshold < i128::MAX / MONEY_SCALE}) -> bool{v: v}))]
fn exact_threshold_is_included(threshold: i128) -> bool {
    flux_core::meets_threshold(threshold * MONEY_SCALE, threshold, MONEY_SCALE)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{0 < threshold && threshold < i128::MAX / MONEY_SCALE}) -> bool{v: v}))]
fn one_unit_below_threshold_is_excluded(threshold: i128) -> bool {
    !flux_core::meets_threshold(threshold * MONEY_SCALE - 1, threshold, MONEY_SCALE)
}

#[cfg_attr(flux, flux::sig(fn(threshold: i128{0 < threshold && threshold < i128::MAX / MONEY_SCALE}) -> bool{v: v}))]
fn one_unit_above_threshold_is_included(threshold: i128) -> bool {
    flux_core::meets_threshold(threshold * MONEY_SCALE + 1, threshold, MONEY_SCALE)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v}))]
fn infinite_retention_zero_storage_never_flags() -> bool {
    !flux_core::meets_threshold(0, DEFAULT_THRESHOLD, MONEY_SCALE)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v}))]
fn missing_retention_is_the_infinite_signal() -> bool {
    flux_core::indefinite_retention(false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v}))]
fn finite_retention_is_not_the_infinite_signal() -> bool {
    !flux_core::indefinite_retention(true)
}

#[cfg_attr(flux, flux::sig(fn(days_ago: i128{days_ago >= 0}, stale_after_days: i128{stale_after_days > 0}) -> bool{result: result == (days_ago > stale_after_days)}))]
fn stale_signal_is_strictly_older_than_policy(days_ago: i128, stale_after_days: i128) -> bool {
    flux_core::past_stale_threshold(days_ago, stale_after_days)
}
#[cfg_attr(flux, flux::sig(fn(cost: i128{cost <= 0}, threshold: i128, scale: i128{scale == MONEY_SCALE}) -> bool{v: v}))]
fn nonpositive_cost_never_flags(cost: i128, threshold: i128, scale: i128) -> bool {
    !flux_core::meets_threshold(cost, threshold, scale)
}
