pub const PROJECTION_SECONDS: u64 = 30 * 24 * 60 * 60;
pub const VCPU_PROJECTION_DENOMINATOR: u128 = 1000 * 3600;
pub const MEMORY_PROJECTION_DENOMINATOR: u128 = 1000 * 1024 * 3600;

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

#[cfg_attr(flux, flux::sig(fn(age_seconds: u64, lookback_seconds: u64, vcpu_milli: u32, memory_milli_mib: u32) -> bool[age_seconds >= lookback_seconds && vcpu_milli > 0 && memory_milli_mib > 0]))]
pub(super) fn orphan_quantity_is_eligible(
    age_seconds: u64,
    lookback_seconds: u64,
    vcpu_milli: u32,
    memory_milli_mib: u32,
) -> bool {
    age_meets_lookback(age_seconds, lookback_seconds) && vcpu_milli > 0 && memory_milli_mib > 0
}

#[cfg_attr(flux, flux::sig(fn(cpu_percent: u8, threshold_percent: u8, window_seconds: u64, required_window_seconds: u64, allocated_vcpu_milli: u32, target_vcpu_milli: u32, minimum_vcpu_milli: u32) -> bool[cpu_percent < threshold_percent && window_seconds >= required_window_seconds && allocated_vcpu_milli > 0 && target_vcpu_milli > 0 && target_vcpu_milli < allocated_vcpu_milli && target_vcpu_milli >= minimum_vcpu_milli]))]
pub(super) fn service_capacity_is_eligible(
    cpu_percent: u8,
    threshold_percent: u8,
    window_seconds: u64,
    required_window_seconds: u64,
    allocated_vcpu_milli: u32,
    target_vcpu_milli: u32,
    minimum_vcpu_milli: u32,
) -> bool {
    cpu_below_threshold(cpu_percent, threshold_percent)
        && window_seconds >= required_window_seconds
        && allocated_vcpu_milli > 0
        && target_vcpu_milli > 0
        && target_vcpu_milli < allocated_vcpu_milli
        && target_vcpu_milli >= minimum_vcpu_milli
}

#[cfg_attr(flux, flux::sig(fn(allocated_vcpu_milli: u32, target_vcpu_milli: u32{target_vcpu_milli < allocated_vcpu_milli}) -> u32[allocated_vcpu_milli - target_vcpu_milli]))]
pub(super) fn reducible_vcpu_milli(allocated_vcpu_milli: u32, target_vcpu_milli: u32) -> u32 {
    allocated_vcpu_milli - target_vcpu_milli
}

#[cfg_attr(flux, flux::sig(fn(quantity_milli: u32, micro_usd_per_hour: u64) -> u128[quantity_milli * PROJECTION_SECONDS * micro_usd_per_hour]))]
pub(super) fn vcpu_projection_numerator(quantity_milli: u32, micro_usd_per_hour: u64) -> u128 {
    quantity_milli as u128 * PROJECTION_SECONDS as u128 * micro_usd_per_hour as u128
}

#[cfg_attr(flux, flux::sig(fn(quantity_milli_mib: u32, micro_usd_per_hour: u64) -> u128[quantity_milli_mib * PROJECTION_SECONDS * micro_usd_per_hour]))]
pub(super) fn memory_projection_numerator(
    quantity_milli_mib: u32,
    micro_usd_per_hour: u64,
) -> u128 {
    quantity_milli_mib as u128 * PROJECTION_SECONDS as u128 * micro_usd_per_hour as u128
}

#[cfg_attr(flux, flux::sig(fn(numerator: u128, denominator: u128) -> bool[denominator > 0 && numerator % denominator == 0]))]
pub(super) fn projection_is_exact(numerator: u128, denominator: u128) -> bool {
    denominator > 0 && numerator % denominator == 0
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(numerator: u128, denominator: u128) -> Option<u128[numerator / denominator]>[denominator > 0 && numerator % denominator == 0]))]
pub(super) fn exact_projection_amount(numerator: u128, denominator: u128) -> Option<u128> {
    if projection_is_exact(numerator, denominator) {
        Some(numerator / denominator)
    } else {
        None
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(amount: u128) -> Option<u64[amount]>[amount <= u64::MAX]))]
pub(super) fn amount_as_u64(amount: u128) -> Option<u64> {
    u64::try_from(amount).ok()
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: u128, right: u128) -> Option<u128[left + right]>[left <= u128::MAX - right]))]
pub(super) fn checked_amount_sum(left: u128, right: u128) -> Option<u128> {
    left.checked_add(right)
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
