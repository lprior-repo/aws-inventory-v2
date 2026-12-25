#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
macro_rules! webs01_core {
    ($($item:item)*) => { verus! { $($item)* } };
}

#[cfg(not(inventory_verus))]
macro_rules! webs01_core {
    ($($item:item)*) => { $($item)* };
}

webs01_core! {
pub(crate) const UNATTACHED_STALE_DAYS: i128 = 31;
pub(crate) const STALE_IOPS_STALE_DAYS: i128 = 31;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == (io1 || io2)))]
#[cfg_attr(flux, flux::sig(fn(io1: bool, io2: bool) -> bool[io1 || io2]))]
#[cfg(any(flux, inventory_verus))]
pub(crate) const fn bills_iops(io1: bool, io2: bool) -> bool {
    io1 || io2
}


#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(scaled_units: i128{scaled_units >= 0 && scaled_units % 10_000 == 0}) -> Option<i128[scaled_units / 10_000]>[true]))]
pub(crate) const fn exact_usd_micros(scaled_units: i128) -> Option<i128> {
    if scaled_units < 0 || scaled_units % 10_000 != 0 {
        return None;
    }
    Some(scaled_units / 10_000)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int * right as int && left as int * right as int <= i128::MAX as int),

    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128{v: v == left * right}>[i128::MIN <= left * right && left * right <= i128::MAX]))]
#[cfg(any(flux, inventory_verus))]
pub(crate) fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int - right as int && left as int - right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int - right as int,
))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128{v: v == left - right}>[i128::MIN <= left - right && left - right <= i128::MAX]))]
#[cfg(any(flux, inventory_verus))]
pub(crate) fn checked_difference(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == (value >= 0)))]
#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool[value >= 0]))]
#[cfg(any(flux, inventory_verus))]
pub(crate) const fn nonnegative(value: i128) -> bool {
    value >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == (rate < 0)))]
#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate < 0]))]
#[cfg(any(flux, inventory_verus))]
pub(crate) const fn negative_rate(rate: i128) -> bool {
    rate < 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == (iops < 0 || rate < 0)))]
#[cfg_attr(flux, flux::sig(fn(iops: i128, rate: i128) -> bool[iops < 0 || rate < 0]))]
#[cfg(any(flux, inventory_verus))]
pub(crate) const fn invalid_iops_inputs(iops: i128, rate: i128) -> bool {
    negative_iops(iops) || negative_rate(rate)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == match iops { Some(value) => value < 0, None => false }))]
#[cfg(any(flux, inventory_verus))]
pub(crate) const fn negative_optional_iops(iops: Option<i128>) -> bool {
    match iops {
        Some(value) => negative_iops(value),
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == (gib >= 0 && !match iops { Some(value) => value < 0, None => false })))]
#[cfg(any(flux, inventory_verus))]
pub(crate) const fn valid_quantities(gib: i128, iops: Option<i128>) -> bool {
    !negative_quantity(gib) && !negative_optional_iops(iops)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == (quantity < 0 || rate < 0)))]
#[cfg_attr(flux, flux::sig(fn(quantity: i128, rate: i128) -> bool[quantity < 0 || rate < 0]))]
#[cfg(any(flux, inventory_verus))]
pub(crate) const fn invalid_storage_inputs(quantity: i128, rate: i128) -> bool {
    !nonnegative(quantity) || negative_rate(rate)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == (quantity < 0)))]
#[cfg_attr(flux, flux::sig(fn(quantity: i128) -> bool[quantity < 0]))]
#[cfg(any(flux, inventory_verus))]
pub(crate) const fn negative_quantity(quantity: i128) -> bool {
    quantity < 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == (iops < 0)))]
#[cfg_attr(flux, flux::sig(fn(iops: i128) -> bool[iops < 0]))]
#[cfg(any(flux, inventory_verus))]
pub(crate) const fn negative_iops(iops: i128) -> bool {
    iops < 0
}


#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == 31int))]
#[cfg_attr(flux, flux::sig(fn(_check: bool) -> i128[31]))]
#[cfg(any(flux, inventory_verus))]
pub(crate) const fn stale_threshold(check: bool) -> i128 {
    if check {
        STALE_IOPS_STALE_DAYS
    } else {
        UNATTACHED_STALE_DAYS
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == (days >= threshold)))]
#[cfg_attr(flux, flux::sig(fn(days: i128, threshold: i128) -> bool[days >= threshold]))]
#[cfg(any(flux, inventory_verus))]
pub(crate) const fn threshold_met(days: i128, threshold: i128) -> bool {
    days >= threshold
}
}
