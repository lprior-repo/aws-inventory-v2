use num_bigint::BigUint;
use std::cmp::Ordering;

use super::{QuotaHeadroom, QuotaPressure};
use crate::ops::quota_value::QuotaQuantity;

#[path = "band.rs"]
mod band;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if at_95 { QuotaPressure::Critical }
        else if at_80 { QuotaPressure::High }
        else { QuotaPressure::BelowWatch },
    at_95 ==> result == QuotaPressure::Critical,
))]
pub(super) fn classify_band(at_80: bool, at_95: bool) -> QuotaPressure {
    match band::classify_band(at_80, at_95) {
        3 => QuotaPressure::Critical,
        2 => QuotaPressure::High,
        1 => QuotaPressure::BelowWatch,
        _ => QuotaPressure::Unknown,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match pressure {
        QuotaPressure::High => Some(80),
        QuotaPressure::Critical => Some(95),
        QuotaPressure::Unknown | QuotaPressure::BelowWatch | QuotaPressure::Unavailable => None,
    },
))]
pub(super) fn threshold_percent(pressure: QuotaPressure) -> Option<u8> {
    match pressure {
        QuotaPressure::High => band::threshold_percent(2),
        QuotaPressure::Critical => band::threshold_percent(3),
        QuotaPressure::Unknown | QuotaPressure::Unavailable | QuotaPressure::BelowWatch => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == !undefined))]
pub(super) fn denominator_is_available(undefined: bool) -> bool {
    band::denominator_is_available(undefined)
}

pub(super) fn at_least_percent(usage: QuotaQuantity, limit: QuotaQuantity, percent: u32) -> bool {
    let scale = usage.scale().max(limit.scale());
    normalize(usage, scale) * BigUint::from(100_u32)
        >= normalize(limit, scale) * BigUint::from(percent)
}

pub(super) fn compare_quantity(left: QuotaQuantity, right: QuotaQuantity) -> Ordering {
    let scale = left.scale().max(right.scale());
    normalize(left, scale).cmp(&normalize(right, scale))
}
pub(super) fn compare_ratio(
    left_usage: QuotaQuantity,
    left_limit: QuotaQuantity,
    right_usage: QuotaQuantity,
    right_limit: QuotaQuantity,
) -> Ordering {
    let scale = left_usage
        .scale()
        .max(left_limit.scale())
        .max(right_usage.scale())
        .max(right_limit.scale());
    let left_usage = normalize(left_usage, scale);
    let left_limit = normalize(left_limit, scale);
    let right_usage = normalize(right_usage, scale);
    let right_limit = normalize(right_limit, scale);
    (left_usage * right_limit).cmp(&(right_usage * left_limit))
}

pub(super) fn headroom(usage: QuotaQuantity, limit: QuotaQuantity) -> Option<QuotaHeadroom> {
    let scale = usage.scale().max(limit.scale());
    let usage = normalize(usage, scale);
    let limit = normalize(limit, scale);
    let (direction, difference) = if usage <= limit {
        (super::HeadroomDirection::Available, limit - usage)
    } else {
        (super::HeadroomDirection::OverLimit, usage - limit)
    };
    let factor = BigUint::from(10_u32).pow(u32::from(scale));
    let whole = u128::try_from(&difference / &factor).ok()?;
    let remainder = u32::try_from(&difference % &factor).ok()?;
    let fractional_millionths = if scale == 0 {
        0
    } else {
        let fractional_scale = u32::from(scale.min(6));
        u32::try_from(BigUint::from(remainder) * BigUint::from(10_u32).pow(6 - fractional_scale))
            .ok()?
    };
    Some(QuotaHeadroom {
        direction,
        whole,
        fractional_millionths,
    })
}

fn normalize(quantity: QuotaQuantity, scale: u8) -> BigUint {
    BigUint::from(quantity.coefficient())
        * BigUint::from(10_u32).pow(u32::from(scale - quantity.scale()))
}
