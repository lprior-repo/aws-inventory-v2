#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Price authority token created only from a resolved regional catalog rate.
/// Monetary values use USD micros per billable unit-month. The token captures
/// the check, source digest, catalog region, service, SKU, dimension, unit,
/// currency and effective/catalog/reporting dates selected by the resolver.
/// Intake additionally binds its reporting date and resource region.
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

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// A proven quantity (metric or alarm count, datapoints, references,
    /// lookback length) is negative or beyond the policy cap.
    InvalidQuantity,
    /// The resolved per-unit rate is negative.
    InvalidRate,
    /// A configured lookback window is non-positive.
    InvalidPolicy,
    /// The proven orphaned-alarm count was not supplied.
    MissingQuantity,
    /// The observation interval (datapoints, metric activity, lookback) is
    /// unavailable.
    MissingObservation,
    /// The dependency scope was not walked, so liveness cannot be decided.
    MissingDependencyScope,
    /// The alarm tier was not reported.
    MissingAlarmKind,
    /// No quote lookup result was supplied.
    MissingRate,
    /// The catalog lookup could not resolve an applicable quote.
    PriceUnavailable(CloudWatchPriceFailure),
    /// Protection or retention status was not observed, so exclusions cannot
    /// be decided.
    MissingExclusion,
    /// A proven retention value is negative.
    InvalidExclusion,
    /// A required multiply/add would overflow i128.
    ArithmeticOverflow,
}

/// Why cleanup guidance is blocked despite a satisfied signal.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExclusionReason {
    /// A protection flag was observed on the resource.
    Protection,
    /// Proven retention at or above the policy floor still needs the data.
    Retention,
}

/// The outcome for one (check, resource) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(tag: int, amount: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings: proven billable units × resolved unit rate.
    #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[0, amount]))]
    Priced { monthly_savings: i128 },
    /// Cost computed but strictly below the check's flag threshold.
    #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[1, amount]))]
    BelowThreshold { monthly_cost: i128 },
    /// Evidence insufficient — no savings claim is made.
    #[cfg_attr(flux, flux::variant((NotAssessedReason) -> Classification[2, 0]))]
    NotAssessed(NotAssessedReason),
    /// The resource kind, namespace, tier or live signal does not match.
    #[cfg_attr(flux, flux::variant(Classification[3, 0]))]
    NotEligible,
    /// A satisfied signal, but protection or retention blocks cleanup
    /// guidance. Never a savings claim.
    #[cfg_attr(flux, flux::variant((ExclusionReason) -> Classification[4, 0]))]
    Excluded(ExclusionReason),
}

/// Mathematical checked multiplication, including the production overflow path.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[
        i128::MIN <= left * right && left * right <= i128::MAX
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == super::checked_mul_spec(left, right),
))]
pub fn checked_mul_i128(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

/// Proven-unit count within `[0, max]`, else the quantity is invalid.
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

/// The single threshold decision: a strictly positive monthly cost at or above
/// the threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero or a loss into a
/// savings claim.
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
