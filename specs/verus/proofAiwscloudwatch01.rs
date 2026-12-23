#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

pub open spec fn positive_billed_bytes(bytes: u64) -> bool {
    bytes > 0
}

pub open spec fn complete_stale_window(days: usize, contiguous: bool, ends_at_window: bool) -> bool {
    days == 90 && contiguous && ends_at_window
}

pub proof fn positive_billed_bytes_uses_strictly_positive_boundary(bytes: u64)
    requires bytes > 0
    ensures positive_billed_bytes(bytes),
{
    assert(bytes > 0);
}

pub proof fn zero_billed_bytes_is_not_positive()
    ensures !positive_billed_bytes(0),
{
    assert(!(0u64 > 0));
}

pub proof fn complete_window_requires_90_days(days: usize, contiguous: bool, ends_at_window: bool)
    ensures complete_stale_window(days, contiguous, ends_at_window) == (days == 90 && contiguous && ends_at_window),
{
    assert(complete_stale_window(days, contiguous, ends_at_window) == (days == 90 && contiguous && ends_at_window));
}

}
