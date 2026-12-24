#[path = "../../crates/assessment/src/waste/wcloudwatch01/flux_core.rs"]
mod flux_core;

#[cfg(flux)]
use flux_core::{
    DailyIncomingObservation, Observed, STALE_LOOKBACK_DAYS, daily_observations_are_zero,
    daily_window_matches_policy, has_positive_billed_bytes,
};

#[cfg(flux)]
fn positive_billed_bytes_boundary(bytes: u64) -> bool {
    has_positive_billed_bytes(bytes) == (bytes > 0)
}

#[cfg(flux)]
fn zero_billed_bytes_is_not_positive() -> bool {
    !has_positive_billed_bytes(0)
}

#[cfg(flux)]
fn complete_window_count_is_ninety(
    day_count: usize,
    contiguous: bool,
    ends_at_window: bool,
) -> bool {
    daily_window_matches_policy(day_count, STALE_LOOKBACK_DAYS, contiguous, ends_at_window)
        == (day_count == 90 && contiguous && ends_at_window)
}

#[cfg(flux)]
fn production_daily_zero_reducer_accepts_ninety_known_zero_observations() -> bool {
    let mut observations = Vec::new();
    let mut index = 0usize;
    while index < STALE_LOOKBACK_DAYS {
        observations.push(DailyIncomingObservation {
            day_utc: index as i64,
            incoming_bytes: Observed::Known(0),
        });
        index += 1;
    }
    daily_observations_are_zero(&observations, 89)
}

#[cfg(flux)]
fn production_daily_zero_reducer_rejects_nonzero_known() -> bool {
    let mut observations = Vec::new();
    let mut index = 0usize;
    while index < STALE_LOOKBACK_DAYS {
        observations.push(DailyIncomingObservation {
            day_utc: index as i64,
            incoming_bytes: if index == 45 {
                Observed::Known(1)
            } else {
                Observed::Known(0)
            },
        });
        index += 1;
    }
    !daily_observations_are_zero(&observations, 89)
}

#[cfg(flux)]
fn production_daily_zero_reducer_excludes_missing_and_partial() -> bool {
    let mut observations = Vec::new();
    let mut index = 0usize;
    while index < STALE_LOOKBACK_DAYS {
        observations.push(DailyIncomingObservation {
            day_utc: index as i64,
            incoming_bytes: if index == 45 {
                Observed::Missing
            } else {
                Observed::Known(0)
            },
        });
        index += 1;
    }
    let missing_is_rejected = !daily_observations_are_zero(&observations, 89);
    observations[45].incoming_bytes = Observed::Partial;
    missing_is_rejected && !daily_observations_are_zero(&observations, 89)
}
