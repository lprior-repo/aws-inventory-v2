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
        None => p95 < 0 || p95 as int / 4 > (i128::MAX as int - 4) / 5,
    })
)]
pub(crate) fn headroom(p95: i128) -> Option<i128> {
    if p95 < 0 || p95 / 4 > (i128::MAX - 4) / 5 {
        return None;
    }
    Some(5 * (p95 / 4) + (5 * (p95 % 4) + 3) / 4)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures match result {
        Some(r) => provisioned >= 0 && floor >= 0 && p95 >= 0
            && r as int == removable_spec(provisioned as int, p95 as int, floor as int),
        None => provisioned < 0 || floor < 0 || p95 < 0
            || p95 as int / 4 > (i128::MAX as int - 4) / 5,
    })
)]
pub(crate) fn removable_units(provisioned: i128, p95: i128, floor: i128) -> Option<i128> {
    if provisioned < 0 || floor < 0 {
        return None;
    }
    match headroom(p95) {
        Some(head) => {
            let target = if head > floor { head } else { floor };
            Some(if provisioned > target { provisioned - target } else { 0 })
        }
        None => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures match result {
        Some(s) => removable >= 0 && rate >= 0 && s as int == removable as int * rate as int,
        None => removable < 0 || rate < 0
            || (removable > 0 && rate as int > i128::MAX as int / removable as int),
    })
)]
pub(crate) fn monthly_savings(removable: i128, rate: i128) -> Option<i128> {
    if removable < 0 || rate < 0 {
        return None;
    }
    if removable != 0 && rate > i128::MAX / removable {
        return None;
    }
    #[cfg(inventory_verus)]
    proof! {
        if removable > 0 {
            assert(removable as int * rate as int <= i128::MAX as int) by (nonlinear_arith)
                requires
                    removable > 0,
                    rate >= 0,
                    rate as int <= i128::MAX as int / removable as int,
            ;
        }
    }
    Some(removable * rate)
}
