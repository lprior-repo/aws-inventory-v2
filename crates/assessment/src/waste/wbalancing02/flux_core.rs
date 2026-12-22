#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
macro_rules! flux_constants {
    ($($item:item)*) => { verus! { $($item)* } };
}

#[cfg(not(inventory_verus))]
macro_rules! flux_constants {
    ($($item:item)*) => { $($item)* };
}

flux_constants! {
pub const LOOKBACK_MS: u64 = 604_800_000;

pub const ZERO_THRESHOLD: u64 = 0;

#[cfg_attr(flux, flux::sig(fn(value: u64) -> bool[value == 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value == 0)))]
pub fn zero_requests_threshold_matches(value: u64) -> bool {
    value == ZERO_THRESHOLD
}

#[cfg_attr(flux, flux::sig(fn(value: u64) -> bool[value == 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value == 0)))]
pub fn zero_connections_threshold_matches(value: u64) -> bool {
    value == ZERO_THRESHOLD
}

#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, lookback: u64) -> bool[
    lookback > 0 && end > start && end.checked_sub(start) == Some(lookback)
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (lookback > 0 && end > start && (end as int) - (start as int) == lookback as int)))]
pub fn interval_matches(start: u64, end: u64, lookback: u64) -> bool {
    match end.checked_sub(start) {
        Some(difference) if difference > 0 => difference == lookback,
        _ => false,
    }
}


#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, observed_at: u64, lookback: u64) -> bool[
    observed_at == end && lookback > 0 && end > start && end.checked_sub(start) == Some(lookback)
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (observed_at == end && lookback > 0 && end > start && (end as int) - (start as int) == lookback as int)))]
pub fn valid_window(start: u64, end: u64, observed_at: u64, lookback: u64) -> bool {
    observed_at == end && interval_matches(start, end, lookback)
}

#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, observed_at: u64) -> bool[
    observed_at == end && end > start && end.checked_sub(start) == Some(604_800_000)
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (observed_at == end && end > start && (end as int) - (start as int) == 604_800_000)))]
pub fn zero_requests_window_matches(start: u64, end: u64, observed_at: u64) -> bool {
    valid_window(start, end, observed_at, LOOKBACK_MS)
}

#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, observed_at: u64) -> bool[
    observed_at == end && end > start && end.checked_sub(start) == Some(604_800_000)
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (observed_at == end && end > start && (end as int) - (start as int) == 604_800_000)))]
pub fn zero_connections_window_matches(start: u64, end: u64, observed_at: u64) -> bool {
    valid_window(start, end, observed_at, LOOKBACK_MS)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[1_680_000_000_000]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == 1_680_000_000_000i128))]
pub fn expected_hours_scaled() -> i128 {
    1_680_000_000_000
}
}
