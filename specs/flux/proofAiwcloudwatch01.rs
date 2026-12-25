#[path = "../../crates/assessment/src/waste/wcloudwatch01/flux_core.rs"]
mod flux_core;

#[cfg(flux)]
use flux_core::{STALE_LOOKBACK_DAYS, daily_window_matches_policy, has_positive_billed_bytes};

#[cfg_attr(flux, flux::sig(fn(bytes: u64) -> bool[true]))]
#[cfg(flux)]
fn positive_billed_bytes_boundary(bytes: u64) -> bool {
    has_positive_billed_bytes(bytes) == (bytes > 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[cfg(flux)]
fn zero_billed_bytes_is_not_positive() -> bool {
    !has_positive_billed_bytes(0)
}

#[cfg_attr(flux, flux::sig(fn(day_count: usize, contiguous: bool, ends_at_window: bool) -> bool[true]))]
#[cfg(flux)]
fn complete_window_count_is_ninety(
    day_count: usize,
    contiguous: bool,
    ends_at_window: bool,
) -> bool {
    daily_window_matches_policy(day_count, STALE_LOOKBACK_DAYS, contiguous, ends_at_window)
        == (day_count == STALE_LOOKBACK_DAYS && contiguous && ends_at_window)
}
