#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires days >= 0, days <= 30,
    ensures result as int == days as int * 86_400_000,
))]
#[cfg_attr(flux, flux::sig(fn(days: i64) -> i64[if days < 0 || days > 30 { 9223372036854775807 } else { days * 86400000 }]))]
pub(super) const fn days_to_milliseconds(days: i64) -> i64 {
    if days < 0 || days > 30 {
        i64::MAX
    } else {
        match days.checked_mul(86_400_000) {
            Some(milliseconds) => milliseconds,
            None => i64::MAX,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result as int == 2_592_000_000))]
#[cfg_attr(flux, flux::sig(fn() -> i64[2592000000]))]
pub(super) const fn lookback_milliseconds() -> i64 {
    days_to_milliseconds(30)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        evaluated_ms >= 0, evaluated_ms <= i64::MAX as int,
        expired_at_ms >= 0, expired_at_ms <= i64::MAX as int,
    ensures result as int == evaluated_ms - expired_at_ms,
))]
#[cfg_attr(flux, flux::sig(fn(evaluated_ms: i128{0 <= evaluated_ms && evaluated_ms <= 9223372036854775807}, expired_at_ms: i128{0 <= expired_at_ms && expired_at_ms <= 9223372036854775807}) -> i128[evaluated_ms - expired_at_ms]))]
pub(super) fn elapsed_difference_ms(evaluated_ms: i128, expired_at_ms: i128) -> i128 {
    match evaluated_ms.checked_sub(expired_at_ms) {
        Some(elapsed_ms) => elapsed_ms,
        None => i128::MIN,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (elapsed_ms < -9_223_372_036_854_775_808 || elapsed_ms > 9_223_372_036_854_775_807),
))]
#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i128) -> bool{v: v == (elapsed_ms < -9223372036854775808 || elapsed_ms > 9223372036854775807)}))]
pub(super) fn elapsed_outside_i64(elapsed_ms: i128) -> bool {
    elapsed_ms < -9_223_372_036_854_775_808i128 || elapsed_ms > 9_223_372_036_854_775_807i128
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (threshold_ms < 0)))]
#[cfg_attr(flux, flux::sig(fn(threshold_ms: i64) -> bool[threshold_ms < 0]))]
pub(super) fn threshold_is_invalid(threshold_ms: i64) -> bool {
    threshold_ms < 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (expired_at_ms >= 0 && evaluated_ms >= 0),
))]
#[cfg_attr(flux, flux::sig(fn(expired_at_ms: i64, evaluated_ms: i64) -> bool[expired_at_ms >= 0 && evaluated_ms >= 0]))]
pub(super) fn expiry_timestamps_are_nonnegative(expired_at_ms: i64, evaluated_ms: i64) -> bool {
    expired_at_ms >= 0 && evaluated_ms >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (0 <= elapsed_ms && elapsed_ms <= lookback_ms),
))]
#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i128, lookback_ms: i128{0 <= lookback_ms}) -> bool[0 <= elapsed_ms && elapsed_ms <= lookback_ms]))]
pub(super) fn elapsed_within_lookback(elapsed_ms: i128, lookback_ms: i128) -> bool {
    0 <= elapsed_ms && elapsed_ms <= lookback_ms
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (elapsed_ms >= threshold_ms)))]
#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i128, threshold_ms: i128{0 <= threshold_ms}) -> bool[elapsed_ms >= threshold_ms]))]
pub(super) fn threshold_reached(elapsed_ms: i128, threshold_ms: i128) -> bool {
    elapsed_ms >= threshold_ms
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (observed_ms < 0 || observed_ms > evaluated_ms)))]
#[cfg_attr(flux, flux::sig(fn(evaluated_ms: i64, observed_ms: i64) -> bool[observed_ms < 0 || observed_ms > evaluated_ms]))]
pub(super) fn price_timestamp_invalid(evaluated_ms: i64, observed_ms: i64) -> bool {
    observed_ms < 0 || observed_ms > evaluated_ms
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    observed_ms >= 0, observed_ms as int <= evaluated_ms as int, lookback_ms >= 0,
    ensures result == (evaluated_ms as int - observed_ms as int > lookback_ms as int),
))]
#[cfg_attr(flux, flux::sig(fn(evaluated_ms: i64{0 <= evaluated_ms}, observed_ms: i64{0 <= observed_ms && observed_ms <= evaluated_ms}, lookback_ms: i64{0 <= lookback_ms}) -> bool[evaluated_ms - observed_ms > lookback_ms]))]
pub(super) fn price_timestamp_stale(evaluated_ms: i64, observed_ms: i64, lookback_ms: i64) -> bool {
    if observed_ms < 0 || observed_ms > evaluated_ms || lookback_ms < 0 {
        return true;
    }
    match evaluated_ms.checked_sub(observed_ms) {
        Some(elapsed_ms) => elapsed_ms > lookback_ms,
        None => true,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (monthly_cost < 0)))]
#[cfg_attr(flux, flux::sig(fn(monthly_cost: i128) -> bool[monthly_cost < 0]))]
pub(super) fn monthly_cost_invalid(monthly_cost: i128) -> bool {
    monthly_cost < 0
}
