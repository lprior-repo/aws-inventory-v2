#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

pub open spec fn headroom_spec(p95: int) -> int {
    (p95 * 5 + 3) / 4
}

pub open spec fn target_spec(p95: int, floor: int) -> int {
    if headroom_spec(p95) > floor { headroom_spec(p95) } else { floor }
}

pub open spec fn removable_spec(provisioned: int, p95: int, floor: int) -> int {
    if provisioned > target_spec(p95, floor) { provisioned - target_spec(p95, floor) } else { 0 }
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures match result {
        Some(h) => p95 >= 0 && h as int == headroom_spec(p95 as int),
        None => p95 < 0 || p95 as int * 5 + 3 > i128::MAX as int,
    })
)]
pub(crate) fn headroom(p95: i128) -> Option<i128> {
    if p95 < 0 {
        return None;
    }
    let scaled = p95.checked_mul(5)?.checked_add(3)?;
    Some(scaled / 4)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures match result {
        Some(r) => provisioned >= 0 && floor >= 0 && p95 >= 0
            && r as int == removable_spec(provisioned as int, p95 as int, floor as int),
        None => provisioned < 0 || floor < 0 || p95 < 0
            || p95 as int * 5 + 3 > i128::MAX as int,
    })
)]
pub(crate) fn removable_units(provisioned: i128, p95: i128, floor: i128) -> Option<i128> {
    if provisioned < 0 || floor < 0 {
        return None;
    }
    let head = headroom(p95)?;
    let target = if head > floor { head } else { floor };
    if provisioned > target {
        provisioned.checked_sub(target)
    } else {
        Some(0)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures match result {
        Some(s) => removable >= 0 && rate >= 0 && s as int == removable as int * rate as int,
        None => removable < 0 || rate < 0
            || removable as int * rate as int > i128::MAX as int,
    })
)]
pub(crate) fn monthly_savings(removable: i128, rate: i128) -> Option<i128> {
    if removable < 0 || rate < 0 {
        return None;
    }
    removable.checked_mul(rate)
}
