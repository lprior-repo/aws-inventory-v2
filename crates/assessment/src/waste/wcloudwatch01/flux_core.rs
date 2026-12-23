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

#[cfg_attr(flux, flux::sig(fn(billed_bytes: u64) -> bool{result: result == (billed_bytes > 0)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (billed_bytes > 0),))]
#[cfg_attr(inventory_verus, allow(dead_code))]
pub fn has_positive_billed_bytes(billed_bytes: u64) -> bool {
    billed_bytes > 0
}

#[cfg_attr(flux, flux::sig(fn(exemption: bool, security_or_audit: bool) -> bool{result: result == (exemption || security_or_audit)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (exemption || security_or_audit),))]
pub fn is_excluded(exemption: bool, security_or_audit: bool) -> bool {
    exemption || security_or_audit
}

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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (day_count == STALE_LOOKBACK_DAYS && dates_contiguous && last_day_matches && observations_are_zero),
))]
pub fn stale_window_matches_policy(
    day_count: usize,
    dates_contiguous: bool,
    last_day_matches: bool,
    observations_are_zero: bool,
) -> bool {
    daily_window_matches_policy(
        day_count,
        STALE_LOOKBACK_DAYS,
        dates_contiguous,
        last_day_matches,
    ) && observations_are_zero
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (stored_bytes > 0 && daily_window_is_zero),
))]
pub fn stale_storage_qualifies(stored_bytes: u64, daily_window_is_zero: bool) -> bool {
    stored_bytes > 0 && daily_window_is_zero
}

pub fn daily_observations_are_zero(
    observations: &[DailyIncomingObservation],
    window_end: i64,
) -> bool {
    if observations.len() != STALE_LOOKBACK_DAYS {
        return false;
    }
    let Some(last) = observations.last() else {
        return false;
    };
    if last.day_utc != window_end {
        return false;
    }
    for pair in observations.windows(2) {
        let Some(first) = pair.first() else {
            return false;
        };
        let Some(second) = pair.last() else {
            return false;
        };
        if first.day_utc.checked_add(1) != Some(second.day_utc) {
            return false;
        }
    }
    for observation in observations {
        if observation.incoming_bytes != Observed::Known(0) {
            return false;
        }
    }
    true
}
