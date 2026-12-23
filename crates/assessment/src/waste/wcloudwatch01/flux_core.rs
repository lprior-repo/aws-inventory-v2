#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observed<T> {
    Known(T),
    Missing,
    Partial,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DailyIncomingObservation {
    pub day_utc: i64,
    pub incoming_bytes: Observed<u64>,
}

pub const STALE_LOOKBACK_DAYS: usize = 90;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (billed_bytes > 0),))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (exemption || security_or_audit),))]
#[cfg_attr(flux, flux::sig(fn(day_count: usize, expected_days: usize, dates_contiguous: bool, last_day_matches: bool) -> bool{result: result == (day_count == expected_days && dates_contiguous && last_day_matches)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (day_count == expected_days && dates_contiguous && last_day_matches),))]
pub fn daily_window_matches_policy(
    day_count: usize,
    expected_days: usize,
    dates_contiguous: bool,
    last_day_matches: bool,
) -> bool {
    day_count == expected_days && dates_contiguous && last_day_matches
}

pub fn daily_observations_are_zero(
    observations: &[DailyIncomingObservation],
    window_end: i64,
) -> bool {