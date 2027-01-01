#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudWatchPriceFailure {
    RegionAbsent,
    NoCandidate,
    UnknownDimension,
    TermAbsent,
    CurrencyAbsent,
    EffectiveDateAbsent,
    TierAbsent,
    Ambiguous,
    ServiceMismatch,
    UnsupportedRate,
    UnsupportedCurrency,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    InvalidPolicy,
    MissingQuantity,
    MissingObservation,
    MissingDependencyScope,
    MissingAlarmKind,
    MissingRate,
    PriceUnavailable(CloudWatchPriceFailure),
    MissingExclusion,
    InvalidExclusion,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExclusionReason {
    Protection,
    Retention,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(tag: int, amount: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[0, amount]))]
    Priced { monthly_savings: i128 },
    #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[1, amount]))]
    BelowThreshold { monthly_cost: i128 },
    #[cfg_attr(flux, flux::variant((NotAssessedReason) -> Classification[2, 0]))]
    NotAssessed(NotAssessedReason),
    #[cfg_attr(flux, flux::variant(Classification[3, 0]))]
    NotEligible,
    #[cfg_attr(flux, flux::variant((ExclusionReason) -> Classification[4, 0]))]
    Excluded(ExclusionReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(count: i128, scaled_rate: i128) -> Option<i128[(count * scaled_rate) / 10_000]>[
        0 <= count * scaled_rate && count * scaled_rate <= i128::MAX
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == super::monthly_micros_spec(count, scaled_rate),
))]
pub fn monthly_micros(count: i128, scaled_rate: i128) -> Option<i128> {
    match count.checked_mul(scaled_rate) {
        Some(scaled) if scaled >= 0 => Some(scaled / 10_000),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(count: i128, max: i128) -> bool[
    count >= 0 && count <= max
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == super::count_valid_spec(count, max),
))]
pub fn count_valid(count: i128, max: i128) -> bool {
    count >= 0 && count <= max
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(cost: i128, threshold: i128) -> Classification[
        if cost > 0 && cost >= threshold { 0 } else { 1 },
        cost
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == super::threshold_classification_spec(cost, threshold),
))]
#[must_use]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    if super::micros::meets_threshold(cost, threshold) {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}
