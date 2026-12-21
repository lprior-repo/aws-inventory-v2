//! Flux contracts target arithmetic kernels called by the production policy
//! classifier; wrappers below only expose exact and adjacent obligations.

#[path = "../../crates/assessment/src/waste/wcontainers08/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(threshold_ms: i64) -> bool[threshold_ms < 0]))]
fn negative_grace_threshold_is_rejected(threshold_ms: i64) -> bool {
    flux_core::threshold_is_invalid(threshold_ms)
}

#[cfg_attr(flux, flux::sig(fn(threshold_ms: i64{0 <= threshold_ms}) -> bool[false]))]
fn nonnegative_grace_threshold_is_admitted(threshold_ms: i64) -> bool {
    flux_core::threshold_is_invalid(threshold_ms)
}

#[cfg_attr(flux, flux::sig(fn(expired_at_ms: i64, evaluated_ms: i64) -> bool[expired_at_ms < 0 || evaluated_ms < 0]))]
fn negative_expiry_or_evaluation_timestamp_is_rejected(
    expired_at_ms: i64,
    evaluated_ms: i64,
) -> bool {
    !flux_core::expiry_timestamps_are_nonnegative(expired_at_ms, evaluated_ms)
}

#[cfg_attr(flux, flux::sig(fn(expired_at_ms: i64{0 <= expired_at_ms}, evaluated_ms: i64{0 <= evaluated_ms}) -> bool[true]))]
fn nonnegative_expiry_and_evaluation_timestamps_are_admitted(
    expired_at_ms: i64,
    evaluated_ms: i64,
) -> bool {
    flux_core::expiry_timestamps_are_nonnegative(expired_at_ms, evaluated_ms)
}

#[cfg_attr(flux, flux::sig(fn(days: i64{0 <= days && days <= 30}) -> i64[days * 86400000]))]
fn production_day_to_milliseconds_preserves_units(days: i64) -> i64 {
    flux_core::days_to_milliseconds(days)
}

#[cfg_attr(flux, flux::sig(fn() -> i64[2592000000]))]
fn production_30_day_lookback_in_milliseconds() -> i64 {
    flux_core::days_to_milliseconds(30)
}

#[cfg_attr(flux, flux::sig(fn() -> i64[0]))]
fn zero_days_convert_to_zero_milliseconds() -> i64 {
    flux_core::days_to_milliseconds(0)
}

#[cfg_attr(flux, flux::sig(fn(evaluated_ms: i64, expired_at_ms: i64) -> i128[evaluated_ms as int - expired_at_ms as int]))]
fn production_timestamp_difference_preserves_milliseconds(
    evaluated_ms: i64,
    expired_at_ms: i64,
) -> i128 {
    flux_core::elapsed_difference_ms(evaluated_ms, expired_at_ms)
}

#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i128{elapsed_ms < -9223372036854775808 || elapsed_ms > 9223372036854775807}) -> bool[true]))]
fn deployed_elapsed_overflow_boundary_is_rejected(elapsed_ms: i128) -> bool {
    flux_core::elapsed_outside_i64(elapsed_ms)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn i64_maximum_elapsed_is_admitted() -> bool {
    !flux_core::elapsed_outside_i64(i128::from(i64::MAX))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn one_above_i64_elapsed_is_overflow() -> bool {
    flux_core::elapsed_outside_i64(i128::from(i64::MAX) + 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn i64_minimum_elapsed_is_admitted() -> bool {
    !flux_core::elapsed_outside_i64(i128::from(i64::MIN))
}

#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i128, lookback_ms: i128{0 <= lookback_ms && lookback_ms <= 2592000000}) -> bool[0 <= elapsed_ms && elapsed_ms <= lookback_ms]))]
fn production_lookback_decision_is_exact(elapsed_ms: i128, lookback_ms: i128) -> bool {
    flux_core::elapsed_within_lookback(elapsed_ms, lookback_ms)
}

#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i128, threshold_ms: i128{0 <= threshold_ms}) -> bool[elapsed_ms >= threshold_ms]))]
fn production_threshold_decision_is_exact(elapsed_ms: i128, threshold_ms: i128) -> bool {
    flux_core::threshold_reached(elapsed_ms, threshold_ms)
}

#[cfg_attr(flux, flux::sig(fn(lookback_ms: i128{0 <= lookback_ms && lookback_ms <= 2592000000}) -> bool[true]))]
fn exact_lookback_end_is_admitted(lookback_ms: i128) -> bool {
    flux_core::elapsed_within_lookback(lookback_ms, lookback_ms)
}

#[cfg_attr(flux, flux::sig(fn(lookback_ms: i128{0 <= lookback_ms && lookback_ms <= 2592000000}) -> bool[false]))]
fn negative_expiry_interval_is_rejected(lookback_ms: i128) -> bool {
    !flux_core::elapsed_within_lookback(-1, lookback_ms)
}

#[cfg_attr(flux, flux::sig(fn(lookback_ms: i128{0 <= lookback_ms && lookback_ms < 2592000000}) -> bool[false]))]
fn one_after_lookback_is_rejected(lookback_ms: i128) -> bool {
    !flux_core::elapsed_within_lookback(lookback_ms + 1, lookback_ms)
}

#[cfg_attr(flux, flux::sig(fn(threshold_ms: i128{0 <= threshold_ms && threshold_ms <= 9223372036854775807}) -> bool[true]))]
fn exact_threshold_is_included(threshold_ms: i128) -> bool {
    flux_core::threshold_reached(threshold_ms, threshold_ms)
}

#[cfg_attr(flux, flux::sig(fn(threshold_ms: i128{0 < threshold_ms && threshold_ms <= 9223372036854775807}) -> bool[false]))]
fn one_before_threshold_is_not_included(threshold_ms: i128) -> bool {
    !flux_core::threshold_reached(threshold_ms - 1, threshold_ms)
}

#[cfg_attr(flux, flux::sig(fn(monthly_cost: i128) -> bool[monthly_cost < 0]))]
fn negative_cost_is_rejected(monthly_cost: i128) -> bool {
    flux_core::monthly_cost_invalid(monthly_cost)
}

#[cfg_attr(flux, flux::sig(fn(monthly_cost: i128) -> bool[!(monthly_cost < 0)]))]
fn zero_and_positive_costs_are_admitted(monthly_cost: i128) -> bool {
    !flux_core::monthly_cost_invalid(monthly_cost)
}

#[cfg_attr(flux, flux::sig(fn(evaluated_ms: i64, observed_ms: i64) -> bool[observed_ms < 0 || observed_ms > evaluated_ms]))]
fn future_or_negative_price_timestamp_is_rejected(evaluated_ms: i64, observed_ms: i64) -> bool {
    flux_core::price_timestamp_invalid(evaluated_ms, observed_ms)
}

#[cfg_attr(flux, flux::sig(fn(evaluated_ms: i64{0 <= evaluated_ms}, observed_ms: i64{0 <= observed_ms && observed_ms <= evaluated_ms}, lookback_ms: i64{0 <= lookback_ms}) -> bool[evaluated_ms as int - observed_ms as int > lookback_ms as int]))]
fn price_staleness_is_exact(evaluated_ms: i64, observed_ms: i64, lookback_ms: i64) -> bool {
    flux_core::price_timestamp_stale(evaluated_ms, observed_ms, lookback_ms)
}

#[cfg_attr(flux, flux::sig(fn(evaluated_ms: i64{0 <= evaluated_ms}) -> bool[false]))]
fn current_price_timestamp_is_admitted(evaluated_ms: i64) -> bool {
    !flux_core::price_timestamp_invalid(evaluated_ms, evaluated_ms)
}

#[cfg_attr(flux, flux::sig(fn(evaluated_ms: i64{0 <= evaluated_ms}) -> bool[true]))]
fn negative_price_timestamp_is_rejected(evaluated_ms: i64) -> bool {
    flux_core::price_timestamp_invalid(evaluated_ms, -1)
}

#[cfg_attr(flux, flux::sig(fn(evaluated_ms: i64, lookback_ms: i64{0 <= lookback_ms && lookback_ms <= evaluated_ms}) -> bool[false]))]
fn exact_price_lookback_end_is_admitted(evaluated_ms: i64, lookback_ms: i64) -> bool {
    !flux_core::price_timestamp_stale(evaluated_ms, evaluated_ms - lookback_ms, lookback_ms)
}

#[cfg_attr(flux, flux::sig(fn(evaluated_ms: i64, lookback_ms: i64{0 <= lookback_ms && lookback_ms < evaluated_ms}) -> bool[true]))]
fn one_beyond_price_lookback_is_stale(evaluated_ms: i64, lookback_ms: i64) -> bool {
    flux_core::price_timestamp_stale(evaluated_ms, evaluated_ms - lookback_ms - 1, lookback_ms)
}
