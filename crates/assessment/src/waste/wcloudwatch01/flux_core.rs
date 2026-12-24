#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
macro_rules! cloudwatch_verus_const {
    ($($item:item)*) => { $($item)* };
}

#[cfg(inventory_verus)]
macro_rules! cloudwatch_verus_const {
    ($($item:item)*) => { verus! { $($item)* } };
}

cloudwatch_verus_const! {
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

#[cfg(inventory_verus)]
verus! {
    pub open spec fn daily_observation_window_is_complete(
        observations: Seq<(i64, i8)>,
        window_end: i64,
    ) -> bool {
        observations.len() == STALE_LOOKBACK_DAYS as int
            && observations[(STALE_LOOKBACK_DAYS - 1) as int].0 == window_end
            && (forall |i: int| 0 <= i && i + 1 < observations.len() ==>
                observations[i].0 as int + 1 == observations[i + 1].0 as int)
    }

    pub open spec fn daily_observations_all_known_zero(
        observations: Seq<(i64, i8)>,
    ) -> bool {
        forall |i: int| 0 <= i < observations.len() ==>
            observations[i].1 == 0i8
    }

    pub open spec fn daily_observations_contain_nonzero_known(
        observations: Seq<(i64, i8)>,
    ) -> bool {
        exists |i: int| 0 <= i < observations.len() && observations[i].1 > 0
    }

    pub open spec fn daily_observations_contain_missing(
        observations: Seq<(i64, i8)>,
    ) -> bool {
        exists |i: int| 0 <= i < observations.len() && observations[i].1 == -1
    }

    pub open spec fn daily_observations_contain_partial(
        observations: Seq<(i64, i8)>,
    ) -> bool {
        exists |i: int| 0 <= i < observations.len() && observations[i].1 == -2
    }

    pub open spec fn daily_observation_window_is_zero(
        observations: Seq<(i64, i8)>,
        window_end: i64,
    ) -> bool {
        daily_observation_window_is_complete(observations, window_end)
            && daily_observations_all_known_zero(observations)
    }
}

#[cfg_attr(flux, flux::sig(fn(observations: &[DailyIncomingObservation][@n], window_end: i64) -> bool{result: result => n == 90}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(
    result => ensures         result == daily_observation_window_is_zero(
            observations@.map(|i: int, observation: DailyIncomingObservation| (
                observation.day_utc,
                match observation.incoming_bytes {
                    Observed::Known(0) => 0i8,
                    Observed::Known(_) => 1i8,
                    Observed::Missing => -1i8,
                    Observed::Partial => -2i8,
                },
            )),
        window_end,
    ),
))]
pub fn daily_observations_are_zero(
    observations: &[DailyIncomingObservation],
    window_end: i64,
) -> bool {
    if observations.len() != 90 {
        return false;
    }
    daily_observations_are_zero_90(observations, window_end)
}

#[cfg_attr(flux, flux::sig(fn(observations: &[DailyIncomingObservation], window_end: i64) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(
    result => ensures result == daily_observation_window_is_zero(
        observations@.map(|i: int, observation: DailyIncomingObservation| (
            observation.day_utc,
            match observation.incoming_bytes {
                Observed::Known(0) => 0i8,
                Observed::Known(_) => 1i8,
                Observed::Missing => -1i8,
                Observed::Partial => -2i8,
            },
        )),
        window_end,
    ),
))]
fn daily_observations_are_zero_90(
    observations: &[DailyIncomingObservation],
    window_end: i64,
) -> bool {
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
        index <= observations.len(),
        observations.len() == STALE_LOOKBACK_DAYS,
        forall |i: int| 0 <= i < index as int ==>
            observations@[i].incoming_bytes == Observed::Known(0),
        forall |i: int| 0 <= i < index as int && i + 1 < observations@.len() ==>
                observations@[i].day_utc as int + 1 == observations@[i + 1].day_utc as int,
        decreases observations.len() - index,
    ))]
    while index < observations.len() {
        let Some(observation) = observations.get(index) else {
            return false;
        };
        if observation.incoming_bytes != Observed::Known(0) {
            #[cfg(inventory_verus)]
            proof! { assert(!daily_observation_window_is_zero(
                observations@.map(|i: int, item: DailyIncomingObservation| (
                    item.day_utc,
                    match item.incoming_bytes {
                        Observed::Known(0) => 0i8,
                        Observed::Known(_) => 1i8,
                        Observed::Missing => -1i8,
                        Observed::Partial => -2i8,
                    },
                )),
                window_end,
            )); }
            return false;
        }
        if let Some(next_index) = index.checked_add(1) {
            if let Some(next) = observations.get(next_index) {
                if observation.day_utc.checked_add(1) != Some(next.day_utc) {
                    #[cfg(inventory_verus)]
                    proof! { assert(!daily_observation_window_is_zero(
                        observations@.map(|i: int, item: DailyIncomingObservation| (
                            item.day_utc,
                            match item.incoming_bytes {
                                Observed::Known(0) => 0i8,
                                Observed::Known(_) => 1i8,
                                Observed::Missing => -1i8,
                                Observed::Partial => -2i8,
                            },
                        )),
                        window_end,
                    )); }
                    return false;
                }
            }
        }
        let Some(next_index) = index.checked_add(1) else {
            return false;
        };
        index = next_index;
    }
    let Some(last) = observations.get(STALE_LOOKBACK_DAYS - 1) else {
        return false;
    };
    if last.day_utc == window_end {
        #[cfg(inventory_verus)]
        proof! { assert(daily_observation_window_is_zero(
            observations@.map(|i: int, item: DailyIncomingObservation| (
                item.day_utc,
                match item.incoming_bytes {
                    Observed::Known(0) => 0i8,
                    Observed::Known(_) => 1i8,
                    Observed::Missing => -1i8,
                    Observed::Partial => -2i8,
                },
            )),
            window_end,
        )); }
    } else {
        #[cfg(inventory_verus)]
        proof! { assert(!daily_observation_window_is_zero(
            observations@.map(|i: int, item: DailyIncomingObservation| (
                item.day_utc,
                match item.incoming_bytes {
                    Observed::Known(0) => 0i8,
                    Observed::Known(_) => 1i8,
                    Observed::Missing => -1i8,
                    Observed::Partial => -2i8,
                },
            )),
            window_end,
        )); }
    }
    last.day_utc == window_end
}
