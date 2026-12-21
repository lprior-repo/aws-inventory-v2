#[path = "flux_core.rs"]
mod flux_core;

pub use flux_core::{CheckId, CoverageDecision, CoverageScope, PlanKind};

#[cfg(inventory_verus)]
use vstd::prelude::*;





pub use flux_core::plan_kind_matches;




#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingCoverageObservation,
    MissingLookback,
    IncompleteLookback,
    MissingBilledUsage,
    MissingResourceBinding,
    MissingPeriodBinding,
    MissingPrice,
    PriceUnitMismatch,
    InvalidQuantity,
    Protected,
    Retained,
    ArithmeticOverflow,
    PricePeriodMismatch,
    PriceDimensionMismatch,
    PricePartitionMismatch,
    PriceRegionMismatch,
    PriceCurrencyMismatch,
    PriceUsageMismatch,
}

impl NotAssessedReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingCoverageObservation => "missing_coverage_observation",
            Self::MissingLookback => "missing_lookback",
            Self::IncompleteLookback => "incomplete_lookback",
            Self::MissingBilledUsage => "missing_billed_usage",
            Self::MissingResourceBinding => "missing_resource_binding",
            Self::MissingPeriodBinding => "missing_period_binding",
            Self::MissingPrice => "missing_price",
            Self::PriceUnitMismatch => "price_unit_mismatch",
            Self::InvalidQuantity => "invalid_quantity",
            Self::Protected => "protected",
            Self::Retained => "retained",
            Self::ArithmeticOverflow => "arithmetic_overflow",
            Self::PricePeriodMismatch => "price_period_mismatch",
            Self::PriceDimensionMismatch => "price_dimension_mismatch",
            Self::PricePartitionMismatch => "price_partition_mismatch",
            Self::PriceRegionMismatch => "price_region_mismatch",
            Self::PriceCurrencyMismatch => "price_currency_mismatch",
            Self::PriceUsageMismatch => "price_usage_mismatch",
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn coverage_is_unscoped(scope: CoverageScope) -> bool {
        scope == CoverageScope::Unscoped
    }
}

#[cfg_attr(flux, flux::sig(fn(scope: CoverageScope[@scope]) -> bool{v: v == (scope == 0)}))]
pub fn is_unscoped(scope: CoverageScope) -> bool {
    matches!(scope, CoverageScope::Unscoped)
}

pub use flux_core::{coverage_is_admissible, is_below_threshold};

#[cfg(inventory_verus)]
verus! {
    pub open spec fn threshold_matches(coverage: i128, threshold: i128) -> bool {
        0 <= coverage && coverage < threshold
    }
}

#[cfg_attr(flux, flux::sig(fn(coverage: i128, threshold: i128) -> bool{v: v == (0 <= coverage && coverage < threshold)}))]
pub fn is_below_threshold(coverage: i128, threshold: i128) -> bool {
    coverage >= 0 && coverage < threshold
}

#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageFailure {
    #[cfg_attr(flux, flux::variant(CoverageFailure[0]))]
    MissingCoverageObservation,
    #[cfg_attr(flux, flux::variant(CoverageFailure[1]))]
    MissingLookback,
    #[cfg_attr(flux, flux::variant(CoverageFailure[2]))]
    InvalidQuantity,
    #[cfg_attr(flux, flux::variant(CoverageFailure[3]))]
    IncompleteLookback,
}


#[cfg(inventory_verus)]
verus! {
    pub open spec fn classify_coverage_spec(
        scope: CoverageScope,
        coverage: Option<i128>,
        lookback: Option<i128>,
        required_lookback: i128,
        threshold: i128,
    ) -> CoverageDecision {
        if scope == CoverageScope::SubjectScoped {
            CoverageDecision::NotEligible
        } else if scope == CoverageScope::Unknown {
            CoverageDecision::NotAssessed(CoverageFailure::MissingCoverageObservation)
        } else if coverage is None {
            CoverageDecision::NotAssessed(CoverageFailure::MissingCoverageObservation)
        } else if lookback is None {
            CoverageDecision::NotAssessed(CoverageFailure::MissingLookback)
        } else {
            let observed = coverage->Some_0;
            let interval = lookback->Some_0;
            if observed < 0 || observed > 1000 {
                CoverageDecision::NotAssessed(CoverageFailure::InvalidQuantity)
            } else if interval < 0 {
                CoverageDecision::NotAssessed(CoverageFailure::InvalidQuantity)
            } else if interval < required_lookback {
                CoverageDecision::NotAssessed(CoverageFailure::IncompleteLookback)
            } else if threshold_matches(observed, threshold) {
                CoverageDecision::Flagged
            } else {
                CoverageDecision::BelowThreshold
            }
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(id: CheckId[@check], plan: PlanKind[@plan], scope: CoverageScope[@scope], coverage: Option<i128>, lookback: Option<i128>, required_lookback: i128, threshold: i128) -> CoverageDecision[if check != plan || scope == 1 { CoverageDecision[3, 0] } else if scope == 2 { CoverageDecision[2, CoverageFailure[0]] } else if coverage is None { CoverageDecision[2, CoverageFailure[0]] } else if lookback is None { CoverageDecision[2, CoverageFailure[1]] } else if coverage->Some_0 < 0 || coverage->Some_0 > 1000 || lookback->Some_0 < 0 { CoverageDecision[2, CoverageFailure[2]] } else if lookback->Some_0 < required_lookback { CoverageDecision[2, CoverageFailure[3]] } else if coverage->Some_0 < threshold { CoverageDecision[0, 0] } else { CoverageDecision[1, 0] }]))]
pub fn classify_plan_coverage(
    id: CheckId,
    plan: PlanKind,
    scope: CoverageScope,
    coverage: Option<i128>,
    lookback: Option<i128>,
    required_lookback: i128,
    threshold: i128,
) -> CoverageDecision {
    if !plan_kind_matches(id, plan) {
        CoverageDecision::NotEligible
    } else {
        classify_coverage(scope, coverage, lookback, required_lookback, threshold)
    }
}

pub fn classify_coverage(
    scope: CoverageScope,
    coverage: Option<i128>,
    lookback: Option<i128>,
    required_lookback: i128,
    threshold: i128,
) -> CoverageDecision {
    if !is_unscoped(scope) {
        return if scope == CoverageScope::SubjectScoped {
            CoverageDecision::NotEligible
        } else {
            CoverageDecision::NotAssessed(CoverageFailure::MissingCoverageObservation)
        };
    }
    let Some(observed) = coverage else {
        return CoverageDecision::NotAssessed(CoverageFailure::MissingCoverageObservation);
    };
    let Some(interval) = lookback else {
        return CoverageDecision::NotAssessed(CoverageFailure::MissingLookback);
    };
    if !coverage_is_admissible(observed) || interval < 0 {
        return CoverageDecision::NotAssessed(CoverageFailure::InvalidQuantity);
    }
    if interval < required_lookback {
        return CoverageDecision::NotAssessed(CoverageFailure::IncompleteLookback);
    }
    if is_below_threshold(observed, threshold) {
        CoverageDecision::Flagged
    } else {
        CoverageDecision::BelowThreshold
    }
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn billed_usage_spec(
        coverage_period: Option<u64>,
        billed_period: Option<u64>,
        billed_hours: Option<i128>,
        billed_unit_is_hours: bool,
        lookback_hours: i128,
    ) -> Result<i128, NotAssessedReason> {
        if coverage_period is None || billed_period is None
            || coverage_period->Some_0 != billed_period->Some_0 {
            Err(NotAssessedReason::MissingPeriodBinding)
        } else if billed_hours is None {
            Err(NotAssessedReason::MissingBilledUsage)
        } else {
            let product = lookback_hours as int * 10_000_000_000;
            if product < i128::MIN as int || product > i128::MAX as int {
                Err(NotAssessedReason::ArithmeticOverflow)
            } else {
                let maximum = product as i128;
                let observed = billed_hours->Some_0;
                if !billed_unit_is_hours || observed < 0 || observed > maximum {
                    Err(NotAssessedReason::InvalidQuantity)
                } else {
                    Ok(observed)
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == billed_usage_spec(
        coverage_period,
        billed_period,
        billed_hours,
        billed_unit_is_hours,
        lookback_hours,
    ),
))]
pub fn validated_billed_hours(
    coverage_period: Option<u64>,
    billed_period: Option<u64>,
    billed_hours: Option<i128>,
    billed_unit_is_hours: bool,
    lookback_hours: i128,
) -> Result<i128, NotAssessedReason> {
    if coverage_period.is_none() || billed_period.is_none() || coverage_period != billed_period {
        return Err(NotAssessedReason::MissingPeriodBinding);
    }
    let Some(observed) = billed_hours else {
        return Err(NotAssessedReason::MissingBilledUsage);
    };
    let Some(maximum) = lookback_hours.checked_mul(10_000_000_000) else {
        return Err(NotAssessedReason::ArithmeticOverflow);
    };
    if !billed_unit_is_hours || observed < 0 || observed > maximum {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    Ok(observed)
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn publication_period_matches_spec(
        coverage_period: Option<u64>,
        observation_period: u64,
    ) -> bool {
        coverage_period is None || coverage_period->Some_0 == observation_period
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == publication_period_matches_spec(coverage_period, observation_period),
))]
pub fn publication_period_matches(coverage_period: Option<u64>, observation_period: u64) -> bool {
    match coverage_period {
        Some(period) => period == observation_period,
        None => true,
    }
}

/// Convert exact 10^-10 USD units to whole micro-USD without rounding.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (scaled_units >= 0
        && scaled_units % 10_000 == 0
        && scaled_units / 10_000 <= u64::MAX as i128),
    result.is_some() ==> result->Some_0 as i128 == scaled_units / 10_000,
))]
pub fn observed_cost_micros(scaled_units: i128) -> Option<u64> {
    if scaled_units < 0 || scaled_units % 10_000 != 0 {
        return None;
    }
    u64::try_from(scaled_units / 10_000).ok()
}

#[cfg(inventory_verus)]
mod proofs {
    use super::*;
    use vstd::prelude::*;

    verus! {
        pub proof fn observed_cost_micros_exact_recovery_witnesses() {
            assert(observed_cost_micros(1_440_000_000_000) == Some(144_000_000));
            assert(observed_cost_micros(1_440).is_none());
            assert(observed_cost_micros(-10_000i128).is_none());
        }

        pub proof fn accepted_adverse_and_threshold_witnesses() {
            assert(classify_coverage(
                CoverageScope::Unscoped,
                Some(900),
                Some(720),
                720,
                950,
            ) == CoverageDecision::Flagged);
            assert(classify_coverage(
                CoverageScope::Unknown,
                Some(900),
                Some(720),
                720,
                950,
            ) == CoverageDecision::NotAssessed(
                CoverageFailure::MissingCoverageObservation,
            ));
            assert(classify_coverage(
                CoverageScope::SubjectScoped,
                Some(900),
                Some(720),
                720,
                950,
            ) == CoverageDecision::NotEligible);
            assert(classify_coverage(
                CoverageScope::Unscoped,
                Some(900),
                Some(719),
                720,
                950,
            ) == CoverageDecision::NotAssessed(CoverageFailure::IncompleteLookback));
            assert(classify_coverage(
                CoverageScope::Unscoped,
                Some(950),
                Some(720),
                720,
                950,
            ) == CoverageDecision::BelowThreshold);
            assert(classify_coverage(
                CoverageScope::Unscoped,
                Some(949),
                Some(720),
                720,
                950,
            ) == CoverageDecision::Flagged);
            assert(classify_coverage(
                CoverageScope::Unscoped,
                Some(951),
                Some(720),
                720,
                950,
            ) == CoverageDecision::BelowThreshold);
        }
    }
}
