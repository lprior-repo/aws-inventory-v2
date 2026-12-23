#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[path = "../../crates/assessment/src/waste/wcloudwatch01/flux_core.rs"]
mod flux_core;

use flux_core::{STALE_LOOKBACK_DAYS, stale_storage_qualifies, stale_window_matches_policy};
use vstd::prelude::*;

verus! {

pub proof fn stale_window_policy_rejects_incomplete_evidence(
    day_count: usize,
    dates_contiguous: bool,
    last_day_matches: bool,
    observations_are_zero: bool,
)
    requires day_count != STALE_LOOKBACK_DAYS
        || !dates_contiguous
        || !last_day_matches
        || !observations_are_zero,
    ensures !stale_window_matches_policy(
        day_count,
        dates_contiguous,
        last_day_matches,
        observations_are_zero,
    ),
{
    assert(!stale_window_matches_policy(
        day_count,
        dates_contiguous,
        last_day_matches,
        observations_are_zero,
    ));
}

pub proof fn stale_window_policy_accepts_complete_zero_ingest(
    day_count: usize,
    dates_contiguous: bool,
    last_day_matches: bool,
)
    requires day_count == STALE_LOOKBACK_DAYS && dates_contiguous && last_day_matches,
    ensures stale_window_matches_policy(day_count, dates_contiguous, last_day_matches, true),
{
    assert(stale_window_matches_policy(day_count, dates_contiguous, last_day_matches, true));
}

pub proof fn stale_storage_zero_bytes_rejected(window_is_zero: bool)
    ensures !stale_storage_qualifies(0, window_is_zero),
{
    assert(!stale_storage_qualifies(0, window_is_zero));
}

pub proof fn stale_storage_requires_zero_window(stored_bytes: u64)
    requires stored_bytes > 0,
    ensures !stale_storage_qualifies(stored_bytes, false),
{
    assert(!stale_storage_qualifies(stored_bytes, false));
}

pub proof fn stale_storage_positive_and_zero_window_qualifies(stored_bytes: u64)
    requires stored_bytes > 0,
    ensures stale_storage_qualifies(stored_bytes, true),
{
    assert(stale_storage_qualifies(stored_bytes, true));
}

pub proof fn stale_storage_positive_boundary_cannot_be_weakened(
    stored_bytes: u64,
    daily_window_is_zero: bool,
)
    requires daily_window_is_zero,
    ensures stale_storage_qualifies(stored_bytes, daily_window_is_zero)
        == (stored_bytes > 0),
{
    assert(stale_storage_qualifies(stored_bytes, daily_window_is_zero)
        == (stored_bytes > 0));
}


}
