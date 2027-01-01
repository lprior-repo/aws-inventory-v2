#[cfg(inventory_verus)]
use verus_builtin_macros::proof;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn required_rcu_spec(p95: i128, service_floor_rcu: i128) -> int {
        let scaled = (5int * p95 as int + 3) / 4;
        if scaled > service_floor_rcu as int {
            scaled
        } else {
            service_floor_rcu as int
        }
    }

    pub open spec fn removable_capacity_spec(
        min_rcu: i128,
        p95_rcu: i128,
        service_floor_rcu: i128,
    ) -> Option<i128> {
        if p95_rcu < 0 || service_floor_rcu < 0 || min_rcu < 0 || 5int * p95_rcu as int + 3 > i128::MAX as int {
            None
        } else {
            let required = required_rcu_spec(p95_rcu, service_floor_rcu);
            if required > min_rcu as int {
            Some(0i128)
        } else {
            let removable = min_rcu as int - required;
            if removable <= i128::MAX as int {
                Some(removable as i128)
            } else {
                None
            }
        }
        }
    }

    pub open spec fn monthly_capacity_premium_spec(excess: i128, rate: i128) -> Option<i128> {
        if excess <= 0 || rate == 0 {
            Some(0i128)
        } else if rate < 0 {
            None
        } else {
            let units = excess as int * 720int;
            let amount = units * rate as int;
            if i128::MIN as int <= units && units <= i128::MAX as int
                && i128::MIN as int <= amount && amount <= i128::MAX as int {
                Some(amount as i128)
            } else {
                None
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    min_rcu >= 0,
    p95_rcu >= 0,
    service_floor_rcu >= 0,
    ensures result == removable_capacity_spec(min_rcu, p95_rcu, service_floor_rcu),
))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    min_rcu: i128{0 <= min_rcu},
    p95_rcu: i128{0 <= p95_rcu && p95_rcu <= (i128::MAX - 3) / 5},
    service_floor_rcu: i128{0 <= service_floor_rcu}
) -> Option<i128[if (5 * p95_rcu + 3) / 4 > service_floor_rcu {
    if min_rcu > (5 * p95_rcu + 3) / 4 { min_rcu - (5 * p95_rcu + 3) / 4 } else { 0 }
} else if min_rcu > service_floor_rcu { min_rcu - service_floor_rcu } else { 0 }]>[
    0 <= (if (5 * p95_rcu + 3) / 4 > service_floor_rcu {
        if min_rcu > (5 * p95_rcu + 3) / 4 { min_rcu - (5 * p95_rcu + 3) / 4 } else { 0 }
    } else if min_rcu > service_floor_rcu { min_rcu - service_floor_rcu } else { 0 }) &&
    (if (5 * p95_rcu + 3) / 4 > service_floor_rcu {
        if min_rcu > (5 * p95_rcu + 3) / 4 { min_rcu - (5 * p95_rcu + 3) / 4 } else { 0 }
    } else if min_rcu > service_floor_rcu { min_rcu - service_floor_rcu } else { 0 }) <= i128::MAX
]))]
#[allow(clippy::question_mark)]
pub(super) fn removable_capacity(
    min_rcu: i128,
    p95_rcu: i128,
    service_floor_rcu: i128,
) -> Option<i128> {
    if min_rcu < 0 || p95_rcu < 0 || service_floor_rcu < 0 {
        return None;
    }
    let scaled = match p95_rcu.checked_mul(5) {
        Some(value) => value,
        None => return None,
    };
    let amplified_value = match scaled.checked_add(3) {
        Some(value) => value,
        None => return None,
    };
    let scaled_floor = amplified_value / 4;
    let required = if scaled_floor > service_floor_rcu {
        scaled_floor
    } else {
        service_floor_rcu
    };
    if min_rcu > required {
        min_rcu.checked_sub(required)
    } else {
        Some(0)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(excess: i128, rate: i128) -> Option<i128[if excess <= 0 || rate == 0 { 0 } else { excess * 720 * rate }]>[excess <= 0 || rate == 0 || rate > 0 && excess * 720 <= i128::MAX && excess * 720 * rate <= i128::MAX]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == monthly_capacity_premium_spec(excess, rate),
))]
pub(super) fn monthly_capacity_premium(excess: i128, rate: i128) -> Option<i128> {
    if excess <= 0 {
        return Some(0);
    }
    if rate < 0 {
        return None;
    }
    if rate == 0 {
        return Some(0);
    }
    match excess.checked_mul(720) {
        Some(units) => units.checked_mul(rate),
        None => None,
    }
}
