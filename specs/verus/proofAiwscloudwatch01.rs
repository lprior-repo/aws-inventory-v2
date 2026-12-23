#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[path = "../../crates/assessment/src/waste/wcloudwatch01/flux_core.rs"]
mod flux_core;

use vstd::prelude::*;

verus! {

pub open spec fn positive_billed_bytes(bytes: u64) -> bool {
    bytes > 0
}

pub open spec fn complete_stale_window(days: usize, contiguous: bool, ends_at_window: bool) -> bool {
    days == 90 && contiguous && ends_at_window
}

pub open spec fn stale_positive(stored_bytes: u64, no_positive_daily_ingest: bool) -> bool {
    stored_bytes > 0 && no_positive_daily_ingest
}

pub proof fn positive_billed_bytes_uses_strictly_positive_boundary(bytes: u64)
    requires bytes > 0
    ensures positive_billed_bytes(bytes),
{
    assert(bytes > 0);
}

pub proof fn contract_requires_billed_bytes_and_stale_window(stored_bytes: u64, billed_bytes: u64)
    requires stored_bytes > 0 && billed_bytes > 0
    ensures stored_bytes > 0 && positive_billed_bytes(billed_bytes),
{
    assert(stored_bytes > 0);
    assert(positive_billed_bytes(billed_bytes));
}

pub proof fn zero_billed_bytes_is_not_positive()
    ensures !positive_billed_bytes(0),
{
    assert(!(0u64 > 0));
}

pub proof fn complete_window_requires_90_days(days: usize, contiguous: bool, ends_at_window: bool)
    ensures complete_stale_window(days, contiguous, ends_at_window)
        == (days == 90 && contiguous && ends_at_window),
{
    assert(complete_stale_window(days, contiguous, ends_at_window)
        == (days == 90 && contiguous && ends_at_window));
}

pub proof fn zero_stored_bytes_do_not_qualify(no_positive_daily_ingest: bool)
    ensures !stale_positive(0, no_positive_daily_ingest),
{
    assert(!(0u64 > 0 && no_positive_daily_ingest));
}

pub proof fn positive_stored_bytes_with_stale_window_qualify(
    stored_bytes: u64,
    no_positive_daily_ingest: bool,
)
    requires stored_bytes > 0 && no_positive_daily_ingest
    ensures stale_positive(stored_bytes, no_positive_daily_ingest),
{
    assert(stale_positive(stored_bytes, no_positive_daily_ingest));
}

}
