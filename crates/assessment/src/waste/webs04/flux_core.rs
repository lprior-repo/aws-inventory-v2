//! Pure EBS arithmetic and evidence gates shared by production and Flux proofs.

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(crate) const USD_MICROS_SCALE: i128 = 10_000;
pub(crate) const UNMOUNTED_MIN_DAYS: i128 = 7;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(p95: i128{p95 >= 0}) -> Option<i128[(5 * p95 + 3) / 4]>[
        i128::MIN <= 5 * p95 && 5 * p95 <= i128::MAX
            && i128::MIN <= 5 * p95 + 3 && 5 * p95 + 3 <= i128::MAX
    ])
)]
pub(crate) fn headroom(p95: i128) -> Option<i128> {
    let scaled = match p95.checked_mul(5) {
        Some(scaled) => scaled,
        None => return None,
    };
    let numerator = match scaled.checked_add(3) {
        Some(numerator) => numerator,
        None => return None,
    };
    Some(numerator / 4)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(p95: i128{p95 >= 0}, floor: i128) -> Option<i128[
        if (5 * p95 + 3) / 4 > floor {
            (5 * p95 + 3) / 4
        } else {
            floor
        }
    ]>[
        i128::MIN <= 5 * p95 && 5 * p95 <= i128::MAX
            && i128::MIN <= 5 * p95 + 3 && 5 * p95 + 3 <= i128::MAX
    ])
)]
pub(crate) fn target(p95: i128, floor: i128) -> Option<i128> {
    let head = match headroom(p95) {
        Some(head) => head,
        None => return None,
    };
    Some(if head > floor { head } else { floor })
}

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(provisioned: i128, target: i128) -> bool[provisioned > target])
)]
pub(crate) fn io2_has_removable_quantity(provisioned: i128, target: i128) -> bool {
    provisioned > target
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(gib: i128, days: i128) -> bool[gib > 0 && days >= 7])
)]
pub(crate) fn unmounted_capacity_qualifies(gib: i128, days: i128) -> bool {
    gib > 0 && days >= UNMOUNTED_MIN_DAYS
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(
        provisioned: Option<i128[@provisioned]>[@provisioned_present],
        observation: Option<i128[@observation]>[@observation_present],
        window_complete: bool,
        floor: i128
    ) -> bool[
        provisioned_present && observation_present && window_complete
            && 0 <= provisioned && 0 <= observation
            && i128::MIN <= 5 * observation && 5 * observation <= i128::MAX
            && i128::MIN <= 5 * observation + 3 && 5 * observation + 3 <= i128::MAX
            && provisioned > (5 * observation + 3) / 4
            && provisioned > floor
    ])
)]
pub(crate) fn io2_price_gate(
    provisioned: Option<i128>,
    observation: Option<i128>,
    window_complete: bool,
    floor: i128,
) -> bool {
    let (provisioned, observation) = match (provisioned, observation) {
        (Some(provisioned), Some(observation)) => (provisioned, observation),
        _ => return false,
    };
    if provisioned < 0 || observation < 0 || !window_complete {
        return false;
    }
    match target(observation, floor) {
        Some(target) => provisioned > target,
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(
        gib: Option<i128[@gib]>[@gib_present],
        days: Option<i128[@days]>[@days_present]
    ) -> bool[gib_present && days_present && 0 < gib && 7 <= days])
)]
pub(crate) fn unmounted_price_gate(gib: Option<i128>, days: Option<i128>) -> bool {
    match (gib, days) {
        (Some(gib), Some(days)) => gib > 0 && days >= UNMOUNTED_MIN_DAYS,
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(scaled_amount: i128) -> Option<i128{
        v: v == scaled_amount / 10_000 && 0 <= v
    }>[scaled_amount >= 0 && scaled_amount % 10_000 == 0])
)]
pub(crate) fn scaled_usd_micros(scaled_amount: i128) -> Option<i128> {
    if scaled_amount < 0 || scaled_amount % USD_MICROS_SCALE != 0 {
        None
    } else {
        Some(scaled_amount / USD_MICROS_SCALE)
    }
}
