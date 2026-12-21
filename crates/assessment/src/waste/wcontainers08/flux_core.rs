//! Small arithmetic gates used by the deployed expired-preview classifier.
//! Flux contracts live on these exact production functions.

const DAY_MS: i64 = 86_400_000;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(days: i64{0 <= days && days <= 30}) -> i64[days * 86400000]))]
pub(super) const fn days_to_milliseconds(days: i64) -> i64 {
    days * DAY_MS
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(evaluated_ms: i64, expired_at_ms: i64) -> i128[evaluated_ms as int - expired_at_ms as int]))]
pub(super) fn elapsed_difference_ms(evaluated_ms: i64, expired_at_ms: i64) -> i128 {
    i128::from(evaluated_ms) - i128::from(expired_at_ms)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i128) -> bool[elapsed_ms < -9223372036854775808 || elapsed_ms > 9223372036854775807]))]
pub(super) fn elapsed_outside_i64(elapsed_ms: i128) -> bool {
    elapsed_ms < i128::from(i64::MIN) || elapsed_ms > i128::from(i64::MAX)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(threshold_ms: i64) -> bool[threshold_ms < 0]))]
pub(super) fn threshold_is_invalid(threshold_ms: i64) -> bool {
    threshold_ms < 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(expired_at_ms: i64, evaluated_ms: i64) -> bool[expired_at_ms >= 0 && evaluated_ms >= 0]))]
pub(super) fn expiry_timestamps_are_nonnegative(expired_at_ms: i64, evaluated_ms: i64) -> bool {
    expired_at_ms >= 0 && evaluated_ms >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i128, lookback_ms: i128{0 <= lookback_ms}) -> bool[0 <= elapsed_ms && elapsed_ms <= lookback_ms]))]
pub(super) fn elapsed_within_lookback(elapsed_ms: i128, lookback_ms: i128) -> bool {
    0 <= elapsed_ms && elapsed_ms <= lookback_ms
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i128, threshold_ms: i128{0 <= threshold_ms}) -> bool[elapsed_ms >= threshold_ms]))]
pub(super) fn threshold_reached(elapsed_ms: i128, threshold_ms: i128) -> bool {
    elapsed_ms >= threshold_ms
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(evaluated_ms: i64, observed_ms: i64) -> bool[observed_ms < 0 || observed_ms > evaluated_ms]))]
pub(super) fn price_timestamp_invalid(evaluated_ms: i64, observed_ms: i64) -> bool {
    observed_ms < 0 || observed_ms > evaluated_ms
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(evaluated_ms: i64{0 <= evaluated_ms}, observed_ms: i64{0 <= observed_ms && observed_ms <= evaluated_ms}, lookback_ms: i64{0 <= lookback_ms}) -> bool[evaluated_ms as int - observed_ms as int > lookback_ms as int]))]
pub(super) fn price_timestamp_stale(evaluated_ms: i64, observed_ms: i64, lookback_ms: i64) -> bool {
    i128::from(evaluated_ms) - i128::from(observed_ms) > i128::from(lookback_ms)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(monthly_cost: i128) -> bool[monthly_cost < 0]))]
pub(super) fn monthly_cost_invalid(monthly_cost: i128) -> bool {
    monthly_cost < 0
}
