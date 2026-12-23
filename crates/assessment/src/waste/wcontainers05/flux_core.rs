#[cfg_attr(flux, flux::sig(fn(age_seconds: u64, lookback_seconds: u64) -> bool[age_seconds >= lookback_seconds]))]
pub(super) fn age_meets_lookback(age_seconds: u64, lookback_seconds: u64) -> bool {
    age_seconds >= lookback_seconds
}

#[cfg_attr(flux, flux::sig(fn(cpu_percent: u8, threshold_percent: u8) -> bool[cpu_percent < threshold_percent]))]
pub(super) fn cpu_below_threshold(cpu_percent: u8, threshold_percent: u8) -> bool {
    cpu_percent < threshold_percent
}

#[cfg_attr(flux, flux::sig(fn(p95_tenths_percent: u16, threshold_tenths_percent: u16) -> bool[p95_tenths_percent <= threshold_tenths_percent]))]
pub(super) fn p95_at_or_below_threshold(
    p95_tenths_percent: u16,
    threshold_tenths_percent: u16,
) -> bool {
    p95_tenths_percent <= threshold_tenths_percent
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(started_at: u64, now: u64) -> Option<u64[now - started_at]>[now >= started_at]))]
pub(super) fn elapsed_since(started_at: u64, now: u64) -> Option<u64> {
    now.checked_sub(started_at)
}

#[cfg_attr(flux, flux::sig(fn(started_at: u64, now: u64, lookback_seconds: u64) -> bool[now >= started_at && now - started_at >= lookback_seconds]))]
pub(super) fn elapsed_meets_lookback(started_at: u64, now: u64, lookback_seconds: u64) -> bool {
    match elapsed_since(started_at, now) {
        Some(age) => age >= lookback_seconds,
        None => false,
    }
}
