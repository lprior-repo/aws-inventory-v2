#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
#[cfg_attr(flux, flux::sig(fn(p95_tenths_percent: u16, threshold_tenths_percent: u16) -> bool[p95_tenths_percent <= threshold_tenths_percent]))]
pub(super) fn p95_at_or_below_threshold(
    p95_tenths_percent: u16,
    threshold_tenths_percent: u16,
) -> bool {
    p95_tenths_percent <= threshold_tenths_percent
}

#[cfg(flux)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(started_at: u64, now: u64, lookback_seconds: u64) -> bool[now >= started_at && now - started_at > lookback_seconds]))]
pub(super) fn elapsed_exceeds_lookback(started_at: u64, now: u64, lookback_seconds: u64) -> bool {
    if now < started_at {
        return false;
    }
    now - started_at > lookback_seconds
}
