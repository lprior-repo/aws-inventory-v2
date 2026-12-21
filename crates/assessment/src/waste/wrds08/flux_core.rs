#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(value: i128, minimum: i128) -> bool[value >= minimum]))]
pub(crate) fn threshold_met(value: i128, minimum: i128) -> bool {
    value >= minimum
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(started_at: i64, ended_at: i64, complete: bool) -> bool[started_at <= ended_at && complete]))]
pub(crate) fn observation_interval_valid(started_at: i64, ended_at: i64, complete: bool) -> bool {
    started_at <= ended_at && complete
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[i128::MIN <= left * right && left * right <= i128::MAX]))]
pub(crate) fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(scaled_usd: i128) -> bool[scaled_usd > 0 && scaled_usd % 10000 == 0]))]
pub(crate) fn scaled_usd_is_exact(scaled_usd: i128) -> bool {
    scaled_usd > 0 && scaled_usd % 10000 == 0
}
