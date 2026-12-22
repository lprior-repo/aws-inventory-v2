#[cfg_attr(not(flux), allow(dead_code))]
#[path = "../../crates/assessment/src/waste/wbalancing02/flux_core.rs"]
mod flux_core;

#[cfg(flux)]
extern crate flux_core as flux_std_specs;

#[cfg_attr(flux, flux::sig(fn(value: u64) -> bool[value == 0]))]
#[cfg_attr(not(flux), allow(dead_code))]
fn zero_requests_threshold_is_exact_for_all_counts(value: u64) -> bool {
    flux_core::zero_requests_threshold_matches(value)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[cfg_attr(not(flux), allow(dead_code))]
fn zero_requests_accepts_exact_zero() -> bool {
    flux_core::zero_requests_threshold_matches(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[cfg_attr(not(flux), allow(dead_code))]
fn zero_requests_rejects_one_request() -> bool {
    flux_core::zero_requests_threshold_matches(1)
}

#[cfg_attr(flux, flux::sig(fn(value: u64) -> bool[value == 0]))]
#[cfg_attr(not(flux), allow(dead_code))]
fn zero_connections_threshold_is_exact_for_all_counts(value: u64) -> bool {
    flux_core::zero_connections_threshold_matches(value)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[cfg_attr(not(flux), allow(dead_code))]
fn zero_connections_accepts_exact_zero() -> bool {
    flux_core::zero_connections_threshold_matches(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[cfg_attr(not(flux), allow(dead_code))]
fn zero_connections_rejects_one_connection() -> bool {
    flux_core::zero_connections_threshold_matches(1)
}

#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, observed_at: u64) -> bool[
    observed_at == end && end > start && end.checked_sub(start) == Some(604_800_000)
]))]
fn zero_requests_window_contract_for_all_timestamps(
    start: u64,
    end: u64,
    observed_at: u64,
) -> bool {
    flux_core::zero_requests_window_matches(start, end, observed_at)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn zero_requests_accepts_exact_complete_window() -> bool {
    flux_core::zero_requests_window_matches(0, 604_800_000, 604_800_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_requests_rejects_one_millisecond_short_window() -> bool {
    flux_core::zero_requests_window_matches(0, 604_799_999, 604_799_999)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_requests_rejects_one_millisecond_long_window() -> bool {
    flux_core::zero_requests_window_matches(0, 604_800_001, 604_800_001)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_requests_rejects_misaligned_observation_time() -> bool {
    flux_core::zero_requests_window_matches(0, 604_800_000, 604_799_999)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_requests_rejects_non_increasing_window() -> bool {
    flux_core::zero_requests_window_matches(604_800_000, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, observed_at: u64) -> bool[
    observed_at == end && end > start && end.checked_sub(start) == Some(604_800_000)
]))]
fn zero_connections_window_contract_for_all_timestamps(
    start: u64,
    end: u64,
    observed_at: u64,
) -> bool {
    flux_core::zero_connections_window_matches(start, end, observed_at)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn zero_connections_accepts_exact_complete_window() -> bool {
    flux_core::zero_connections_window_matches(0, 604_800_000, 604_800_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_connections_rejects_one_millisecond_short_window() -> bool {
    flux_core::zero_connections_window_matches(0, 604_799_999, 604_799_999)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_connections_rejects_one_millisecond_long_window() -> bool {
    flux_core::zero_connections_window_matches(0, 604_800_001, 604_800_001)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_connections_rejects_misaligned_observation_time() -> bool {
    flux_core::zero_connections_window_matches(0, 604_800_000, 604_799_999)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_connections_rejects_non_increasing_window() -> bool {
    flux_core::zero_connections_window_matches(604_800_000, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[1_680_000_000_000]))]
fn seven_day_window_converts_to_scaled_hours() -> i128 {
    flux_core::expected_hours_scaled()
}
