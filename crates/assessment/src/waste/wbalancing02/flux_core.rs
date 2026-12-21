//! Arithmetic kernel shared by the balancing policies and their Flux obligations.

/// Seven days in the millisecond unit used by CloudWatch observation timestamps.
pub const LOOKBACK_MS: u64 = 604_800_000;

/// Zero events is the threshold for both deployed checks.
pub const ZERO_THRESHOLD: u64 = 0;

/// Threshold gate applied by production for the zero-requests policy.
#[cfg_attr(flux, flux::sig(fn(value: u64) -> bool[value == 0]))]
pub fn zero_requests_threshold_matches(value: u64) -> bool {
    value == ZERO_THRESHOLD
}

/// Threshold gate applied by production for the zero-connections policy.
#[cfg_attr(flux, flux::sig(fn(value: u64) -> bool[value == 0]))]
pub fn zero_connections_threshold_matches(value: u64) -> bool {
    value == ZERO_THRESHOLD
}

/// A complete observation window has increasing endpoints and exact duration.
#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, lookback: u64) -> bool[
    end > start && end - start == lookback
]))]
pub fn interval_matches(start: u64, end: u64, lookback: u64) -> bool {
    end > start && end - start == lookback
}

/// An observation is timestamped at the end of its complete interval.
#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, observed_at: u64, lookback: u64) -> bool[
    observed_at == end && end > start && end - start == lookback
]))]
pub fn valid_window(start: u64, end: u64, observed_at: u64, lookback: u64) -> bool {
    observed_at == end && interval_matches(start, end, lookback)
}

/// Complete-window gate for the zero-requests policy.
#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, observed_at: u64) -> bool[
    observed_at == end && end > start && end - start == 604_800_000
]))]
pub fn zero_requests_window_matches(start: u64, end: u64, observed_at: u64) -> bool {
    valid_window(start, end, observed_at, LOOKBACK_MS)
}

/// Complete-window gate for the zero-connections policy.
#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, observed_at: u64) -> bool[
    observed_at == end && end > start && end - start == 604_800_000
]))]
pub fn zero_connections_window_matches(start: u64, end: u64, observed_at: u64) -> bool {
    valid_window(start, end, observed_at, LOOKBACK_MS)
}

/// Seven days of hourly buckets, represented at the price crate's scale.
#[cfg_attr(flux, flux::sig(fn() -> i128[1_680_000_000_000]))]
pub fn expected_hours_scaled() -> i128 {
    i128::from(LOOKBACK_MS / 3_600_000) * 10_000_000_000
}
