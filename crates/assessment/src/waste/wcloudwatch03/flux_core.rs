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
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[
    i128::MIN <= left * right && left * right <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == super::checked_mul_fits(left, right),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
pub fn checked_mul_i128(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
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
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}
