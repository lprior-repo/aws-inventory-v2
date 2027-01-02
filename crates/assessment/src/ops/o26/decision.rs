#[cfg(not(any(inventory_verus, flux)))]
use super::QuotaHeadroom;
#[cfg(not(any(inventory_verus, flux)))]
use crate::ops::quota_value::QuotaQuantity;
#[cfg(not(any(inventory_verus, flux)))]
use num_bigint::BigUint;
#[cfg(not(any(inventory_verus, flux)))]
use std::cmp::Ordering;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "band.rs"]
mod band;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(rank: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotaPressure {
    #[cfg_attr(flux, flux::variant(QuotaPressure[0]))]
    Unavailable,
    #[cfg_attr(flux, flux::variant(QuotaPressure[1]))]
    Unknown,
    #[cfg_attr(flux, flux::variant(QuotaPressure[2]))]
    BelowWatch,
    #[cfg_attr(flux, flux::variant(QuotaPressure[3]))]
    High,
    #[cfg_attr(flux, flux::variant(QuotaPressure[4]))]
    Critical,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    Verified,
    Unknown,
    Unavailable,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn pressure_rank_spec(pressure: QuotaPressure) -> u8 {
        match pressure {
            QuotaPressure::Unavailable => 0u8,
            QuotaPressure::Unknown => 1u8,
            QuotaPressure::BelowWatch => 2u8,
            QuotaPressure::High => 3u8,
            QuotaPressure::Critical => 4u8,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if at_95 { QuotaPressure::Critical }
        else if at_80 { QuotaPressure::High }
        else { QuotaPressure::BelowWatch },
    at_95 ==> result == QuotaPressure::Critical,
))]
#[cfg_attr(flux, flux::sig(fn(at_80: bool, at_95: bool) -> QuotaPressure[if at_95 { 4 } else if at_80 { 3 } else { 2 }]))]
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
    result == if denominator_undefined { QuotaPressure::Unavailable }
        else if !utilization_known { QuotaPressure::Unknown }
        else if at_95 { QuotaPressure::Critical }
        else if at_80 { QuotaPressure::High }
        else { QuotaPressure::BelowWatch },
))]
#[cfg_attr(flux, flux::sig(fn(denominator_undefined: bool, utilization_known: bool, at_80: bool, at_95: bool) -> QuotaPressure[if denominator_undefined { 0 } else if !utilization_known { 1 } else if at_95 { 4 } else if at_80 { 3 } else { 2 }]))]
pub(super) fn classify_ratio(
    denominator_undefined: bool,
    utilization_known: bool,
    at_80: bool,
    at_95: bool,
) -> QuotaPressure {
    if denominator_undefined {
        QuotaPressure::Unavailable
    } else if !utilization_known {
        QuotaPressure::Unknown
    } else {
        classify_band(at_80, at_95)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match pressure {
        QuotaPressure::High => Some(80u8),
        QuotaPressure::Critical => Some(95u8),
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
#[cfg_attr(flux, flux::sig(fn(undefined: bool) -> bool[!undefined]))]
pub(super) fn denominator_is_available(undefined: bool) -> bool {
    band::denominator_is_available(undefined)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == pressure_rank_spec(pressure)))]
#[cfg_attr(flux, flux::sig(fn(pressure: QuotaPressure[@rank]) -> u8[rank]))]
pub(super) fn pressure_rank(pressure: QuotaPressure) -> u8 {
    match pressure {
        QuotaPressure::Unavailable => 0,
        QuotaPressure::Unknown => 1,
        QuotaPressure::BelowWatch => 2,
        QuotaPressure::High => 3,
        QuotaPressure::Critical => 4,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (pressure_rank_spec(left) > pressure_rank_spec(right))))]
#[cfg_attr(flux, flux::sig(fn(left: QuotaPressure[@left_rank], right: QuotaPressure[@right_rank]) -> bool[left_rank > right_rank]))]
pub(super) fn pressure_precedes(left: QuotaPressure, right: QuotaPressure) -> bool {
    pressure_rank(left) > pressure_rank(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (!denominator_undefined && utilization_known),
))]
#[cfg_attr(flux, flux::sig(fn(denominator_undefined: bool, utilization_known: bool) -> bool[!denominator_undefined && utilization_known]))]
pub(super) fn ratio_is_available(denominator_undefined: bool, utilization_known: bool) -> bool {
    denominator_is_available(denominator_undefined) && utilization_known
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == ratio_available))]
#[cfg_attr(flux, flux::sig(fn(ratio_available: bool) -> bool[ratio_available]))]
pub(super) fn headroom_is_published(ratio_available: bool) -> bool {
    ratio_available
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == ratio_available))]
#[cfg_attr(flux, flux::sig(fn(ratio_available: bool) -> bool[ratio_available]))]
pub(super) fn exhaustion_is_published(ratio_available: bool) -> bool {
    ratio_available
}

#[cfg(not(any(inventory_verus, flux)))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "BigUint arithmetic is arbitrary precision"
)]
pub(super) fn at_least_percent(usage: &QuotaQuantity, limit: &QuotaQuantity, percent: u32) -> bool {
    let scale = usage.scale().max(limit.scale());
    normalize(usage, scale) * BigUint::from(100_u32)
        >= normalize(limit, scale) * BigUint::from(percent)
}

#[cfg(not(any(inventory_verus, flux)))]
pub(super) fn compare_quantity(left: &QuotaQuantity, right: &QuotaQuantity) -> Ordering {
    let scale = left.scale().max(right.scale());
    normalize(left, scale).cmp(&normalize(right, scale))
}

#[cfg(not(any(inventory_verus, flux)))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "BigUint arithmetic is arbitrary precision"
)]
pub(super) fn compare_ratio(
    left_usage: &QuotaQuantity,
    left_limit: &QuotaQuantity,
    right_usage: &QuotaQuantity,
    right_limit: &QuotaQuantity,
) -> Ordering {
    let scale = left_usage
        .scale()
        .max(left_limit.scale())
        .max(right_usage.scale())
        .max(right_limit.scale());
    let inner_left_usage = normalize(left_usage, scale);
    let inner_left_limit = normalize(left_limit, scale);
    let inner_right_usage = normalize(right_usage, scale);
    let inner_right_limit = normalize(right_limit, scale);
    (inner_left_usage * inner_right_limit).cmp(&(inner_right_usage * inner_left_limit))
}

#[cfg(not(any(inventory_verus, flux)))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "BigUint arithmetic is arbitrary precision; subtraction and division are guarded"
)]
pub(super) fn headroom(usage: &QuotaQuantity, limit: &QuotaQuantity) -> Option<QuotaHeadroom> {
    let scale = usage.scale().max(limit.scale());
    let inner_usage = normalize(usage, scale);
    let inner_limit = normalize(limit, scale);
    let (direction, difference) = if inner_usage <= inner_limit {
        (
            super::HeadroomDirection::Available,
            inner_limit - inner_usage,
        )
    } else {
        (
            super::HeadroomDirection::OverLimit,
            inner_usage - inner_limit,
        )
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

#[cfg(not(any(inventory_verus, flux)))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "BigUint arithmetic is arbitrary precision and scale is normalized"
)]
fn normalize(quantity: &QuotaQuantity, scale: u8) -> BigUint {
    BigUint::from(quantity.coefficient())
        * BigUint::from(10_u32).pow(u32::from(scale - quantity.scale()))
}
