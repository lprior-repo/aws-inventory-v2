#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const PROJECTION_SECONDS: u64 = 30 * 24 * 60 * 60;
pub const VCPU_PROJECTION_DENOMINATOR: u128 = 1000 * 3600;
pub const MEMORY_PROJECTION_DENOMINATOR: u128 = 1000 * 1024 * 3600;

#[cfg_attr(flux, flux::sig(fn(allocated_vcpu_milli: u32, target_vcpu_milli: u32) -> Option<u32[allocated_vcpu_milli - target_vcpu_milli]>[allocated_vcpu_milli > target_vcpu_milli]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (target_vcpu_milli as int <= allocated_vcpu_milli as int),
    result is Some ==> result->Some_0 as int == allocated_vcpu_milli as int - target_vcpu_milli as int,
))]
pub(super) fn reducible_vcpu_milli(
    allocated_vcpu_milli: u32,
    target_vcpu_milli: u32,
) -> Option<u32> {
    allocated_vcpu_milli.checked_sub(target_vcpu_milli)
}

#[cfg_attr(flux, flux::sig(fn(quantity_milli: u32, micro_usd_per_hour: u64) -> Option<u128[quantity_milli * PROJECTION_SECONDS * micro_usd_per_hour]>))]
pub(super) fn vcpu_projection_numerator(
    quantity_milli: u32,
    micro_usd_per_hour: u64,
) -> Option<u128> {
    u128::from(quantity_milli)
        .checked_mul(u128::from(PROJECTION_SECONDS))
        .and_then(|amount| amount.checked_mul(u128::from(micro_usd_per_hour)))
}

#[cfg_attr(flux, flux::sig(fn(quantity_milli_mib: u32, micro_usd_per_hour: u64) -> Option<u128[quantity_milli_mib * PROJECTION_SECONDS * micro_usd_per_hour]>))]
pub(super) fn memory_projection_numerator(
    quantity_milli_mib: u32,
    micro_usd_per_hour: u64,
) -> Option<u128> {
    u128::from(quantity_milli_mib)
        .checked_mul(u128::from(PROJECTION_SECONDS))
        .and_then(|amount| amount.checked_mul(u128::from(micro_usd_per_hour)))
}

#[cfg_attr(flux, flux::sig(fn(numerator: u128, denominator: u128) -> bool[denominator > 0 && numerator % denominator == 0]))]
pub(super) fn projection_is_exact(numerator: u128, denominator: u128) -> bool {
    denominator > 0 && numerator.is_multiple_of(denominator)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(numerator: u128, denominator: u128) -> Option<u128[numerator / denominator]>[denominator > 0 && numerator % denominator == 0]))]
pub(super) fn exact_projection_amount(numerator: u128, denominator: u128) -> Option<u128> {
    if projection_is_exact(numerator, denominator) {
        numerator.checked_div(denominator)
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
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (started_at as int <= now as int),
    result is Some ==> result->Some_0 as int == now as int - started_at as int,
))]
pub(super) fn elapsed_since(started_at: u64, now: u64) -> Option<u64> {
    now.checked_sub(started_at)
}

#[cfg_attr(flux, flux::sig(fn(started_at: u64, now: u64, lookback_seconds: u64) -> bool[now >= started_at && now - started_at >= lookback_seconds]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (started_at as int <= now as int
        && now as int - started_at as int >= lookback_seconds as int),
))]
pub(super) fn elapsed_meets_lookback(started_at: u64, now: u64, lookback_seconds: u64) -> bool {
    match elapsed_since(started_at, now) {
        Some(age) => age >= lookback_seconds,
        None => false,
    }
}
