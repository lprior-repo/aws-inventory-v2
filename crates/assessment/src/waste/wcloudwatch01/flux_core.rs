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

#[cfg(not(inventory_verus))]
macro_rules! cloudwatch_verus_const {
    ($($item:item)*) => { $($item)* };
}

#[cfg(inventory_verus)]
macro_rules! cloudwatch_verus_const {
    ($($item:item)*) => { verus! { $($item)* } };
}

cloudwatch_verus_const! {
    pub const STALE_LOOKBACK_DAYS: usize = 90;
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn daily_window_matches_policy_spec(
        day_count: usize,
        expected_days: usize,
        dates_contiguous: bool,
        last_day_matches: bool,
    ) -> bool {
        day_count == expected_days && dates_contiguous && last_day_matches
    }

    pub open spec fn stale_storage_qualifies_spec(
        stored_bytes: u64,
        daily_window_is_zero: bool,
    ) -> bool {
        stored_bytes > 0 && daily_window_is_zero
    }
}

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
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(daily_window_matches_policy_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == daily_window_matches_policy_spec(day_count, expected_days, dates_contiguous, last_day_matches),
))]
pub fn daily_window_matches_policy(
    day_count: usize,
    expected_days: usize,
    dates_contiguous: bool,
    last_day_matches: bool,
) -> bool {
    day_count == expected_days && dates_contiguous && last_day_matches
}

#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(stale_storage_qualifies_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == stale_storage_qualifies_spec(stored_bytes, daily_window_is_zero),
))]
pub fn stale_storage_qualifies(stored_bytes: u64, daily_window_is_zero: bool) -> bool {
    stored_bytes > 0 && daily_window_is_zero
}

pub fn daily_observations_are_zero(
    observations: &[DailyIncomingObservation],
    window_end: i64,
) -> bool {
    let dates_contiguous = observations.windows(2).all(|pair| {
        pair.first()
            .zip(pair.last())
            .is_some_and(|(first, second)| first.day_utc.checked_add(1) == Some(second.day_utc))
    });
    let last_day_matches = observations.last().map(|day| day.day_utc) == Some(window_end);
    if !daily_window_matches_policy(
        observations.len(),
        STALE_LOOKBACK_DAYS,
        dates_contiguous,
        last_day_matches,
    ) {
        return false;
    }
    for observation in observations {
        if observation.incoming_bytes != Observed::Known(0) {
            return false;
        }
    }
    true
}
