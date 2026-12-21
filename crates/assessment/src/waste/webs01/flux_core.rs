#[cfg(flux)]
extern crate flux_core;

pub(crate) const UNATTACHED_STALE_DAYS: i128 = 7;
pub(crate) const STALE_IOPS_STALE_DAYS: i128 = 14;

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(scaled_units: i128) -> Option<i128[scaled_units / 10_000]>[scaled_units % 10_000 == 0]))]
pub(crate) const fn exact_usd_micros(scaled_units: i128) -> Option<i128> {
    if scaled_units % 10_000 == 0 {
        Some(scaled_units / 10_000)
    } else {
        None
    }
}

pub(crate) const GP3_FREE_IOPS: i128 = 3000;
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[
        i128::MIN <= left * right && left * right <= i128::MAX
    ])
)]
pub(crate) fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left - right]>[
        i128::MIN <= left - right && left - right <= i128::MAX
    ])
)]
pub(crate) fn checked_difference(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool[value >= 0]))]
pub(crate) const fn nonnegative(value: i128) -> bool {
    value >= 0
}

#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate < 0]))]
pub(crate) const fn negative_rate(rate: i128) -> bool {
    rate < 0
}

#[cfg_attr(flux, flux::sig(fn(iops: i128, rate: i128) -> bool[iops < 0 || rate < 0]))]
pub(crate) const fn invalid_iops_inputs(iops: i128, rate: i128) -> bool {
    negative_iops(iops) || negative_rate(rate)
}

#[cfg_attr(flux, flux::sig(fn(iops: Option<i128>) -> bool[match iops { Some(value) => value < 0, None => false }]))]
pub(crate) const fn negative_optional_iops(iops: Option<i128>) -> bool {
    match iops {
        Some(value) => negative_iops(value),
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(gib: i128, iops: Option<i128>) -> bool[gib >= 0 && match iops { Some(value) => value >= 0, None => true }]))]
pub(crate) const fn valid_quantities(gib: i128, iops: Option<i128>) -> bool {
    !negative_quantity(gib) && !negative_optional_iops(iops)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128, rate: i128) -> bool[quantity < 0 || rate < 0]))]
pub(crate) const fn invalid_storage_inputs(quantity: i128, rate: i128) -> bool {
    !nonnegative(quantity) || negative_rate(rate)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128) -> bool[quantity < 0]))]
pub(crate) const fn negative_quantity(quantity: i128) -> bool {
    quantity < 0
}

#[cfg_attr(flux, flux::sig(fn(iops: i128) -> bool[iops < 0]))]
pub(crate) const fn negative_iops(iops: i128) -> bool {
    iops < 0
}

#[cfg_attr(flux, flux::sig(fn(gp3: bool) -> i128[if gp3 { GP3_FREE_IOPS } else { 0 }]))]
pub(crate) const fn iops_baseline(gp3: bool) -> i128 {
    if gp3 { GP3_FREE_IOPS } else { 0 }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(gp3: bool, iops: i128{iops >= 0}) -> Option<i128[iops - if gp3 { GP3_FREE_IOPS } else { 0 }]>))]
pub(crate) fn stale_iops_excess(gp3: bool, iops: i128) -> Option<i128> {
    checked_difference(iops, iops_baseline(gp3))
}

#[cfg_attr(flux, flux::sig(fn(gp3: bool, io1: bool, io2: bool) -> bool[gp3 || io1 || io2]))]
pub(crate) const fn bills_iops(gp3: bool, io1: bool, io2: bool) -> bool {
    gp3 || io1 || io2
}

#[cfg_attr(flux, flux::sig(fn(check: bool) -> i128[if check { STALE_IOPS_STALE_DAYS } else { UNATTACHED_STALE_DAYS }]))]
pub(crate) const fn stale_threshold(check: bool) -> i128 {
    if check {
        STALE_IOPS_STALE_DAYS
    } else {
        UNATTACHED_STALE_DAYS
    }
}

#[cfg_attr(flux, flux::sig(fn(days: i128, threshold: i128) -> bool[days >= threshold]))]
pub(crate) const fn threshold_met(days: i128, threshold: i128) -> bool {
    days >= threshold
}
