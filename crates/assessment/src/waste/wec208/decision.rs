#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[path = "flux_core.rs"]
mod flux_core;

pub use flux_core::{CheckId, CoverageDecision, CoverageFailure, CoverageScope, PlanKind};

impl CheckId {
    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::ComputePlanUnscopedCoverage => b"wec208.compute_plan_unscoped_coverage",
            CheckId::Ec2InstancePlanUnscopedCoverage => {
                b"wec208.ec2_instance_plan_unscoped_coverage"
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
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
mod verus_specs {
    use super::*;
    use vstd::prelude::*;

    verus! {
        pub open spec fn scope_is_unscoped_spec(scope: CoverageScope) -> bool {
            scope == CoverageScope::Unscoped
        }

        pub open spec fn coverage_is_unscoped(scope: CoverageScope) -> bool {
            scope == CoverageScope::Unscoped
        }

        pub open spec fn text_matches_spec(left: Seq<char>, right: Seq<char>) -> bool {
            left == right
        }

        pub open spec fn text_is_present_spec(value: Seq<char>) -> bool {
            value.len() > 0
        }

        pub open spec fn plan_kind_matches_spec(id: CheckId, plan: PlanKind) -> bool {
            match (id, plan) {
                (CheckId::ComputePlanUnscopedCoverage, PlanKind::Compute)
                | (CheckId::Ec2InstancePlanUnscopedCoverage, PlanKind::Ec2Instance) => true,
                _ => false,
            }
        }

        pub open spec fn plan_coverage_result_spec(
            id: CheckId,
            plan: PlanKind,
            scope: CoverageScope,
            coverage: Option<i128>,
            lookback: Option<i128>,
            required_lookback: i128,
            threshold: i128,
        ) -> CoverageDecision {
            if !plan_kind_matches_spec(id, plan) {
                CoverageDecision::NotEligible
            } else {
                classify_coverage_spec(scope, coverage, lookback, required_lookback, threshold)
            }
        }

        pub open spec fn classify_coverage_values_spec(
            id: CheckId,
            plan: PlanKind,
            scope: CoverageScope,
            coverage_present: bool,
            coverage_value: i128,
            lookback_present: bool,
            lookback_value: i128,
            required_lookback: i128,
            threshold: i128,
        ) -> CoverageDecision {
            if !plan_kind_matches_spec(id, plan) {
                CoverageDecision::NotEligible
            } else {
                classify_coverage_spec(
                    scope,
                    if coverage_present { Some(coverage_value) } else { None },
                    if lookback_present { Some(lookback_value) } else { None },
                    required_lookback,
                    threshold,
                )
            }
        }

        pub open spec fn threshold_matches(coverage: i128, threshold: i128) -> bool {
            0 <= coverage && coverage < threshold
        }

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
            } else {
                match (coverage, lookback) {
                    (None, _) => CoverageDecision::NotAssessed(
                        CoverageFailure::MissingCoverageObservation,
                    ),
                    (_, None) => CoverageDecision::NotAssessed(CoverageFailure::MissingLookback),
                    (Some(observed), Some(interval)) => {
                        if observed < 0 || observed > 1000 || interval < 0 {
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
        }

        pub open spec fn billed_usage_spec(
            coverage_period: Option<u64>,
            billed_period: Option<u64>,
            billed_hours: Option<i128>,
            billed_unit_is_hours: bool,
            lookback_hours: i128,
        ) -> Result<i128, NotAssessedReason> {
            match (coverage_period, billed_period, billed_hours) {
                (None, _, _) => Err(NotAssessedReason::MissingPeriodBinding),
                (_, None, _) => Err(NotAssessedReason::MissingPeriodBinding),
                (Some(coverage), Some(billed), _) if coverage != billed => {
                    Err(NotAssessedReason::MissingPeriodBinding)
                }
                (_, _, None) => Err(NotAssessedReason::MissingBilledUsage),
                (Some(_), Some(_), Some(observed)) => {
                    let product = lookback_hours as int * 10_000_000_000;
                    if product < i128::MIN as int || product > i128::MAX as int {
                        Err(NotAssessedReason::ArithmeticOverflow)
                    } else {
                        let maximum = product as i128;
                        if !billed_unit_is_hours || observed < 0 || observed > maximum {
                            Err(NotAssessedReason::InvalidQuantity)
                        } else {
                            Ok(observed)
                        }
                    }
                }
            }
        }

        pub open spec fn publication_period_matches_spec(
            coverage_period: Option<u64>,
            observation_period: u64,
        ) -> bool {
            match coverage_period {
                None => true,
                Some(period) => period == observation_period,
            }
        }
    }
}

#[cfg(inventory_verus)]
pub use verus_specs::{
    billed_usage_spec, classify_coverage_spec, classify_coverage_values_spec, coverage_is_unscoped,
    plan_coverage_result_spec, plan_kind_matches_spec, publication_period_matches_spec,
    scope_is_unscoped_spec, text_is_present_spec, text_matches_spec, threshold_matches,
};

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == verus_specs::coverage_is_unscoped(scope),))]
#[cfg_attr(flux, flux::sig(fn(scope: CoverageScope[@scope_index]) -> bool[scope_index == 0]))]
pub fn is_unscoped(scope: CoverageScope) -> bool {
    match scope {
        CoverageScope::Unscoped => true,
        CoverageScope::SubjectScoped | CoverageScope::Unknown => false,
    }
}

pub use flux_core::{coverage_is_admissible, is_below_threshold, plan_kind_matches};

#[cfg(inventory_verus)]
pub mod assessment_guard_specs {
    use super::*;
    use vstd::prelude::*;

    verus! {
        pub open spec fn assessment_eligible_spec(
            id: CheckId,
            plan: PlanKind,
            resource_kind: Seq<char>,
            eligible_kind: Seq<char>,
            subject: Seq<char>,
            resource_id: Seq<char>,
            instance_type: Seq<char>,
        ) -> bool {
            plan_kind_matches_spec(id, plan)
                && text_matches_spec(resource_kind, eligible_kind)
                && text_matches_spec(subject, resource_id)
                && text_is_present_spec(instance_type)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == verus_specs::text_matches_spec(left@, right@),
))]
pub(crate) fn assessment_texts_equal(left: &str, right: &str) -> bool {
    left == right
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == verus_specs::text_is_present_spec(value@),
))]
fn assessment_text_present(value: &str) -> bool {
    !value.is_empty()
}
#[cfg_attr(flux, flux::sig(fn(
    id: CheckId[@check],
    plan: PlanKind[@plan_kind],
    kind_matches: bool[@kind_ok],
    subject_matches: bool[@subject_ok],
    instance_type_present: bool[@type_present],
) -> bool[((check == 0 && plan_kind == 0 || check == 1 && plan_kind == 1) && kind_ok && subject_ok && type_present)]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (plan_kind_matches_spec(id, plan)
        && kind_matches && subject_matches && instance_type_present),
))]
pub(crate) fn assessment_eligible_facts(
    id: CheckId,
    plan: PlanKind,
    kind_matches: bool,
    subject_matches: bool,
    instance_type_present: bool,
) -> bool {
    plan_kind_matches(id, plan) && kind_matches && subject_matches && instance_type_present
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(
    result => ensures
        result == assessment_guard_specs::assessment_eligible_spec(
            id, plan, resource_kind@, eligible_kind@, subject@, resource_id@, instance_type@,
        ),
))]
pub fn assessment_eligible(
    id: CheckId,
    plan: PlanKind,
    resource_kind: &str,
    eligible_kind: &str,
    subject: &str,
    resource_id: &str,
    instance_type: &str,
) -> bool {
    assessment_eligible_facts(
        id,
        plan,
        assessment_texts_equal(resource_kind, eligible_kind),
        assessment_texts_equal(subject, resource_id),
        assessment_text_present(instance_type),
    )
}

#[cfg_attr(flux, flux::sig(fn(
    id: CheckId,
    plan: PlanKind,
    scope: CoverageScope,
    coverage: Option<i128>,
    lookback: Option<i128>,
    required_lookback: i128,
    threshold: i128,
) -> CoverageDecision))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == verus_specs::plan_coverage_result_spec(
        id, plan, scope, coverage, lookback, required_lookback, threshold,
    ),
))]
pub fn classify_plan_coverage(
    id: CheckId,
    plan: PlanKind,
    scope: CoverageScope,
    coverage: Option<i128>,
    lookback: Option<i128>,
    required_lookback: i128,
    threshold: i128,
) -> CoverageDecision {
    match coverage {
        Some(coverage_value) => match lookback {
            Some(lookback_value) => classify_coverage_values(
                id,
                plan,
                scope,
                true,
                coverage_value,
                true,
                lookback_value,
                required_lookback,
                threshold,
            ),
            None => classify_coverage_values(
                id,
                plan,
                scope,
                true,
                coverage_value,
                false,
                0,
                required_lookback,
                threshold,
            ),
        },
        None => match lookback {
            Some(lookback_value) => classify_coverage_values(
                id,
                plan,
                scope,
                false,
                0,
                true,
                lookback_value,
                required_lookback,
                threshold,
            ),
            None => classify_coverage_values(
                id,
                plan,
                scope,
                false,
                0,
                false,
                0,
                required_lookback,
                threshold,
            ),
        },
    }
}

#[cfg_attr(flux, flux::sig(fn(
    scope: CoverageScope,
    coverage: Option<i128>,
    lookback: Option<i128>,
    required_lookback: i128,
    threshold: i128,
) -> CoverageDecision))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == verus_specs::classify_coverage_spec(scope, coverage, lookback, required_lookback, threshold),
))]
pub fn classify_coverage(
    scope: CoverageScope,
    coverage: Option<i128>,
    lookback: Option<i128>,
    required_lookback: i128,
    threshold: i128,
) -> CoverageDecision {
    match coverage {
        Some(coverage_value) => match lookback {
            Some(lookback_value) => classify_coverage_values(
                CheckId::ComputePlanUnscopedCoverage,
                PlanKind::Compute,
                scope,
                true,
                coverage_value,
                true,
                lookback_value,
                required_lookback,
                threshold,
            ),
            None => classify_coverage_values(
                CheckId::ComputePlanUnscopedCoverage,
                PlanKind::Compute,
                scope,
                true,
                coverage_value,
                false,
                0,
                required_lookback,
                threshold,
            ),
        },
        None => match lookback {
            Some(lookback_value) => classify_coverage_values(
                CheckId::ComputePlanUnscopedCoverage,
                PlanKind::Compute,
                scope,
                false,
                0,
                true,
                lookback_value,
                required_lookback,
                threshold,
            ),
            None => classify_coverage_values(
                CheckId::ComputePlanUnscopedCoverage,
                PlanKind::Compute,
                scope,
                false,
                0,
                false,
                0,
                required_lookback,
                threshold,
            ),
        },
    }
}

#[cfg_attr(flux, flux::sig(fn(
    id: CheckId[@check],
    plan: PlanKind[@plan_kind],
    scope: CoverageScope[@scope_index],
    coverage_present: bool[@has_coverage],
    coverage_value: i128,
    lookback_present: bool[@has_lookback],
    lookback_value: i128,
    required_lookback: i128,
    threshold: i128,
) -> CoverageDecision[
    if (check == 0 && plan_kind != 0) || (check == 1 && plan_kind != 1) { 3 }
    else if scope_index == 1 { 3 }
    else if scope_index == 2 || !has_coverage || !has_lookback || coverage_value < 0 || coverage_value > 1000 || lookback_value < 0 { 2 }
    else if lookback_value < required_lookback { 2 }
    else if coverage_value < threshold { 0 } else { 1 },
    if (check == 0 && plan_kind != 0) || (check == 1 && plan_kind != 1) || scope_index == 1 || scope_index == 2 || !has_coverage { 0 }
    else if !has_lookback { 1 }
    else if coverage_value < 0 || coverage_value > 1000 || lookback_value < 0 { 2 }
    else if lookback_value < required_lookback { 3 } else { 0 }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == verus_specs::classify_coverage_values_spec(
        id, plan, scope, coverage_present, coverage_value, lookback_present,
        lookback_value, required_lookback, threshold,
    ),
))]
pub(crate) fn classify_coverage_values(
    id: CheckId,
    plan: PlanKind,
    scope: CoverageScope,
    coverage_present: bool,
    coverage_value: i128,
    lookback_present: bool,
    lookback_value: i128,
    required_lookback: i128,
    threshold: i128,
) -> CoverageDecision {
    match (id, plan) {
        (CheckId::ComputePlanUnscopedCoverage, PlanKind::Compute)
        | (CheckId::Ec2InstancePlanUnscopedCoverage, PlanKind::Ec2Instance) => match scope {
            CoverageScope::SubjectScoped => CoverageDecision::NotEligible,
            CoverageScope::Unknown => {
                CoverageDecision::NotAssessed(CoverageFailure::MissingCoverageObservation)
            }
            CoverageScope::Unscoped if !coverage_present => {
                CoverageDecision::NotAssessed(CoverageFailure::MissingCoverageObservation)
            }
            CoverageScope::Unscoped if !lookback_present => {
                CoverageDecision::NotAssessed(CoverageFailure::MissingLookback)
            }
            CoverageScope::Unscoped
                if !coverage_is_admissible(coverage_value) || lookback_value < 0 =>
            {
                CoverageDecision::NotAssessed(CoverageFailure::InvalidQuantity)
            }
            CoverageScope::Unscoped if lookback_value < required_lookback => {
                CoverageDecision::NotAssessed(CoverageFailure::IncompleteLookback)
            }
            CoverageScope::Unscoped if coverage_value >= 0 && coverage_value < threshold => {
                CoverageDecision::Flagged
            }
            CoverageScope::Unscoped => CoverageDecision::BelowThreshold,
        },
        (CheckId::ComputePlanUnscopedCoverage, PlanKind::Ec2Instance)
        | (CheckId::Ec2InstancePlanUnscopedCoverage, PlanKind::Compute) => {
            CoverageDecision::NotEligible
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(decision: CoverageDecision[@kind, @failure]) -> bool{result: result == (kind == 0)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (decision == CoverageDecision::Flagged),
))]
pub fn is_flagged(decision: CoverageDecision) -> bool {
    match decision {
        CoverageDecision::Flagged => true,
        CoverageDecision::BelowThreshold
        | CoverageDecision::NotAssessed(_)
        | CoverageDecision::NotEligible => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(decision: CoverageDecision[@kind, @failure]) -> u8[kind]))]
pub(crate) fn coverage_decision_kind(decision: CoverageDecision) -> u8 {
    match decision {
        CoverageDecision::Flagged => 0,
        CoverageDecision::BelowThreshold => 1,
        CoverageDecision::NotAssessed(_) => 2,
        CoverageDecision::NotEligible => 3,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(decision: CoverageDecision[@kind, @failure]) -> u8[if kind == 2 { failure } else { 4 }]))]
pub(crate) fn coverage_failure_code(decision: CoverageDecision) -> u8 {
    match decision {
        CoverageDecision::NotAssessed(CoverageFailure::MissingCoverageObservation) => 0,
        CoverageDecision::NotAssessed(CoverageFailure::MissingLookback) => 1,
        CoverageDecision::NotAssessed(CoverageFailure::InvalidQuantity) => 2,
        CoverageDecision::NotAssessed(CoverageFailure::IncompleteLookback) => 3,
        CoverageDecision::Flagged
        | CoverageDecision::BelowThreshold
        | CoverageDecision::NotEligible => 4,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == verus_specs::billed_usage_spec(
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == verus_specs::publication_period_matches_spec(coverage_period, observation_period),
))]
pub fn publication_period_matches(coverage_period: Option<u64>, observation_period: u64) -> bool {
    match coverage_period {
        Some(period) => period == observation_period,
        None => true,
    }
}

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
            assert(1_440_000_000_000i128 % 10_000 == 0);
            assert(1_440_000_000_000i128 / 10_000 == 144_000_000i128);
            assert(1_440i128 % 10_000 != 0);
            assert(-10_000i128 < 0);
        }

        pub proof fn accepted_adverse_and_threshold_witnesses() {
            assert(verus_specs::classify_coverage_spec(
                CoverageScope::Unscoped,
                Some(900),
                Some(720),
                720,
                950,
            ) == CoverageDecision::Flagged);
            assert(verus_specs::classify_coverage_spec(
                CoverageScope::Unknown,
                Some(900),
                Some(720),
                720,
                950,
            ) == CoverageDecision::NotAssessed(
                CoverageFailure::MissingCoverageObservation,
            ));
            assert(verus_specs::classify_coverage_spec(
                CoverageScope::SubjectScoped,
                Some(900),
                Some(720),
                720,
                950,
            ) == CoverageDecision::NotEligible);
            assert(verus_specs::classify_coverage_spec(
                CoverageScope::Unscoped,
                Some(900),
                Some(719),
                720,
                950,
            ) == CoverageDecision::NotAssessed(CoverageFailure::IncompleteLookback));
            assert(verus_specs::classify_coverage_spec(
                CoverageScope::Unscoped,
                Some(950),
                Some(720),
                720,
                950,
            ) == CoverageDecision::BelowThreshold);
            assert(verus_specs::classify_coverage_spec(
                CoverageScope::Unscoped,
                Some(949),
                Some(720),
                720,
                950,
            ) == CoverageDecision::Flagged);
            assert(verus_specs::classify_coverage_spec(
                CoverageScope::Unscoped,
                Some(951),
                Some(720),
                720,
                950,
            ) == CoverageDecision::BelowThreshold);
        }
    }
}
