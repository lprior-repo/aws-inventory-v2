#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[path = "../../crates/assessment/src/waste/wcloudwatch01/flux_core.rs"]
mod flux_core;

use flux_core::{
    STALE_LOOKBACK_DAYS, daily_window_matches_policy, daily_window_matches_policy_spec,
    stale_storage_qualifies, stale_storage_qualifies_spec,
};
use vstd::prelude::*;

verus! {

pub proof fn stale_window_policy_rejects_incomplete_evidence(
    day_count: usize,
    dates_contiguous: bool,
    last_day_matches: bool,
)
    requires day_count != STALE_LOOKBACK_DAYS || !dates_contiguous || !last_day_matches,
    ensures !daily_window_matches_policy_spec(day_count, dates_contiguous, last_day_matches),
{
    assert(!daily_window_matches_policy_spec(day_count, dates_contiguous, last_day_matches));
}

pub proof fn stale_window_policy_accepts_complete_window(
    day_count: usize,
    dates_contiguous: bool,
    last_day_matches: bool,
)
    requires day_count == STALE_LOOKBACK_DAYS && dates_contiguous && last_day_matches,
    ensures daily_window_matches_policy_spec(day_count, dates_contiguous, last_day_matches),
{
    assert(daily_window_matches_policy_spec(day_count, dates_contiguous, last_day_matches));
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

#[cfg_attr(inventory_verus, verus_verify)]
fn witness_production_policy_boundaries() {
    assert(!daily_window_matches_policy(89, 90, true, true));
    assert(!daily_window_matches_policy(90, 90, false, true));
    assert(!daily_window_matches_policy(90, 90, true, false));
    assert(daily_window_matches_policy(90, 90, true, true));
    assert(!stale_storage_qualifies(0, true));
    assert(!stale_storage_qualifies(1, false));
    assert(stale_storage_qualifies(1, true));
    assert(stale_storage_qualifies(u64::MAX, true));
}


}
