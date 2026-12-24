#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[path = "../../crates/assessment/src/waste/wcloudwatch01/flux_core.rs"]
mod flux_core;

use flux_core::{
    DailyIncomingObservation, Observed, STALE_LOOKBACK_DAYS, daily_observation_window_is_complete,
    daily_observation_window_is_zero, daily_observations_all_known_zero,
    daily_observations_are_zero, daily_observations_contain_missing,
    daily_observations_contain_nonzero_known, daily_observations_contain_partial,
    daily_window_matches_policy, daily_window_matches_policy_spec, stale_storage_qualifies,
    stale_storage_qualifies_spec,
};
use vstd::prelude::*;

verus! {

pub proof fn stale_window_policy_rejects_incomplete_evidence(
    day_count: usize,
    dates_contiguous: bool,
    last_day_matches: bool,
)
    requires day_count != STALE_LOOKBACK_DAYS || !dates_contiguous || !last_day_matches,
    ensures !daily_window_matches_policy_spec(
        day_count,
        STALE_LOOKBACK_DAYS,
        dates_contiguous,
        last_day_matches,
    ),
{
    assert(!daily_window_matches_policy_spec(
        day_count,
        STALE_LOOKBACK_DAYS,
        dates_contiguous,
        last_day_matches,
    ));
}

pub proof fn stale_window_policy_accepts_complete_window(
    day_count: usize,
    dates_contiguous: bool,
    last_day_matches: bool,
)
    requires day_count == STALE_LOOKBACK_DAYS && dates_contiguous && last_day_matches,
    ensures daily_window_matches_policy_spec(
        day_count,
        STALE_LOOKBACK_DAYS,
        dates_contiguous,
        last_day_matches,
    ),
{
    assert(daily_window_matches_policy_spec(
        day_count,
        STALE_LOOKBACK_DAYS,
        dates_contiguous,
        last_day_matches,
    ));
}

pub proof fn stale_storage_zero_bytes_rejected(window_is_zero: bool)
    ensures !stale_storage_qualifies_spec(0, window_is_zero),
{
    assert(!stale_storage_qualifies_spec(0, window_is_zero));
}

pub proof fn stale_storage_requires_zero_window(stored_bytes: u64)
    requires stored_bytes > 0,
    ensures !stale_storage_qualifies_spec(stored_bytes, false),
{
    assert(!stale_storage_qualifies_spec(stored_bytes, false));
}

pub proof fn stale_storage_positive_and_zero_window_qualifies(stored_bytes: u64)
    requires stored_bytes > 0,
    ensures stale_storage_qualifies_spec(stored_bytes, true),
{
    assert(stale_storage_qualifies_spec(stored_bytes, true));
}

pub proof fn stale_storage_positive_boundary_cannot_be_weakened(
    stored_bytes: u64,
    daily_window_is_zero: bool,
)
    requires daily_window_is_zero,
    ensures stale_storage_qualifies_spec(stored_bytes, daily_window_is_zero)
        == (stored_bytes > 0),
{
    assert(stale_storage_qualifies_spec(stored_bytes, daily_window_is_zero)
        == (stored_bytes > 0));
}

exec fn witness_production_policy_boundaries() {
    let incomplete_count = daily_window_matches_policy(
        STALE_LOOKBACK_DAYS - 1,
        STALE_LOOKBACK_DAYS,
        true,
        true,
    );
    assert(!incomplete_count);
    let discontinuous = daily_window_matches_policy(
        STALE_LOOKBACK_DAYS,
        STALE_LOOKBACK_DAYS,
        false,
        true,
    );
    assert(!discontinuous);
    let wrong_end = daily_window_matches_policy(
        STALE_LOOKBACK_DAYS,
        STALE_LOOKBACK_DAYS,
        true,
        false,
    );
    assert(!wrong_end);
    let complete = daily_window_matches_policy(
        STALE_LOOKBACK_DAYS,
        STALE_LOOKBACK_DAYS,
        true,
        true,
    );
    assert(complete);
    let empty_storage = stale_storage_qualifies(0, true);
    assert(!empty_storage);
    let active_window = stale_storage_qualifies(1, false);
    assert(!active_window);
    let qualifying_storage = stale_storage_qualifies(1, true);
    assert(qualifying_storage);
    let maximum_storage = stale_storage_qualifies(u64::MAX, true);
    assert(maximum_storage);
}

pub open spec fn observation_pair(observation: DailyIncomingObservation) -> (i64, i8) {
    (
        observation.day_utc,
        match observation.incoming_bytes {
            Observed::Known(0) => 0i8,
            Observed::Known(_) => 1i8,
            Observed::Missing => -1i8,
            Observed::Partial => -2i8,
        },
    )
}

exec fn witness_production_daily_reducer_all_90_observations() {
    let mut observations: Vec<DailyIncomingObservation> = Vec::new();
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= STALE_LOOKBACK_DAYS,
            observations@.len() == index as int,
            forall |i: int| 0 <= i < index as int ==>
                observations@[i].day_utc as int == i &&
                observations@[i].incoming_bytes == Observed::Known(0),
        decreases STALE_LOOKBACK_DAYS - index,
    ))]
    while index < STALE_LOOKBACK_DAYS {
        observations.push(DailyIncomingObservation {
            day_utc: index as i64,
            incoming_bytes: Observed::Known(0),
        });
        index += 1;
    }

    assert(observations@.len() == STALE_LOOKBACK_DAYS as int);
    proof! {
        let all_zero: Seq<(i64, i8)> = observations@.map(
            |_: int, observation: DailyIncomingObservation| observation_pair(observation),
        );
        assert(daily_observation_window_is_complete(all_zero, 89));
        assert(daily_observations_all_known_zero(all_zero));
        assert(daily_observation_window_is_zero(all_zero, 89));
    }
    assert(daily_observations_are_zero(&observations, 89));

    observations[47].incoming_bytes = Observed::Known(1);
    proof! {
        let nonzero: Seq<(i64, i8)> = observations@.map(
            |_: int, observation: DailyIncomingObservation| observation_pair(observation),
        );
        assert(daily_observations_contain_nonzero_known(nonzero));
        assert(!daily_observations_all_known_zero(nonzero));
        assert(!daily_observation_window_is_zero(nonzero, 89));
    }
    assert(!daily_observations_are_zero(&observations, 89));

    observations[47].incoming_bytes = Observed::Missing;
    proof! {
        let missing: Seq<(i64, i8)> = observations@.map(
            |_: int, observation: DailyIncomingObservation| observation_pair(observation),
        );
        assert(daily_observations_contain_missing(missing));
        assert(!daily_observations_all_known_zero(missing));
    }
    assert(!daily_observations_are_zero(&observations, 89));

    observations[47].incoming_bytes = Observed::Partial;
    proof! {
        let partial: Seq<(i64, i8)> = observations@.map(
            |_: int, observation: DailyIncomingObservation| observation_pair(observation),
        );
        assert(daily_observations_contain_partial(partial));
        assert(!daily_observations_all_known_zero(partial));
    }
    assert(!daily_observations_are_zero(&observations, 89));
}


}
