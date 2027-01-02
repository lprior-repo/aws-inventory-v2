use super::micros;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wrds06/core.rs"]
mod core;
pub use core::ClassificationInput;
#[cfg(inventory_verus)]
pub use core::classify_spec as classify_core_spec;
#[cfg(inventory_verus)]
pub use core::classify_values as classify_values_exec;
#[path = "wrds06/flux_core.rs"]
mod flux_core;

#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExtendedSupportPremium,
    PreviousGenerationDelta,
}

impl CheckId {
    pub open spec fn as_str(self) -> Seq<char> {
        match self {
            CheckId::ExtendedSupportPremium => "wrds06.extended_support_premium"@,
            CheckId::PreviousGenerationDelta => "wrds06.previous_generation_delta"@,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenerationClass {
    Current,
    Previous,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsEvidence {
    pub lookback_hours: Option<i128>,
    pub observed_running_hours: Option<i128>,
    pub extended_support_observed: bool,
    pub generation_class: GenerationClass,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ClassRates {
    pub base_rate_per_hour: Option<i128>,
    pub premium_rate_per_hour: Option<i128>,
    pub previous_rate_per_hour: Option<i128>,
    pub current_rate_per_hour: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingRunningHours,
    MissingLookbackHours,
    InvalidInterval,
    MissingBaseRate,
    MissingPremiumRate,
    MissingPreviousRate,
    MissingCurrentRate,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn quantities_valid(e: RdsEvidence) -> bool {
    opt_nonneg(e.observed_running_hours)
        && opt_nonneg(e.lookback_hours)
        && match (e.observed_running_hours, e.lookback_hours) {
            (Some(running), Some(lookback)) => running <= lookback,
            _ => true,
        }
}

pub open spec fn rates_valid(rates: ClassRates) -> bool {
    opt_nonneg(rates.base_rate_per_hour)
        && opt_nonneg(rates.premium_rate_per_hour)
        && opt_nonneg(rates.previous_rate_per_hour)
        && opt_nonneg(rates.current_rate_per_hour)
}

pub open spec fn premium_eligible(e: RdsEvidence) -> bool {
    e.extended_support_observed
}

pub open spec fn previous_generation_eligible(e: RdsEvidence) -> bool {
    e.generation_class == GenerationClass::Previous
}

pub open spec fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    match core::threshold_classification_spec(delta, threshold) {
        (0, amount) => Classification::Priced { monthly_savings: amount },
        (_, amount) => Classification::BelowThreshold { delta: amount },
    }
}

pub open spec fn classify(
    check: CheckId,
    e: RdsEvidence,
    rates: ClassRates,
    threshold: i128,
) -> Classification {
    match core::classify_spec(
        match check {
            CheckId::ExtendedSupportPremium => 0,
            CheckId::PreviousGenerationDelta => 1,
        },
        e.lookback_hours,
        e.observed_running_hours,
        e.extended_support_observed,
        match e.generation_class {
            GenerationClass::Current => 0,
            GenerationClass::Previous => 1,
            GenerationClass::Unknown => 2,
        },
        rates.base_rate_per_hour,
        rates.premium_rate_per_hour,
        rates.previous_rate_per_hour,
        rates.current_rate_per_hour,
        threshold,
    ) {
        (0, amount) => Classification::Priced { monthly_savings: amount },
        (1, amount) => Classification::BelowThreshold { delta: amount },
        (2, _) => Classification::NotEligible,
        (10, _) => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        (11, _) => Classification::NotAssessed(NotAssessedReason::InvalidRate),
        (12, _) => Classification::NotAssessed(NotAssessedReason::MissingRunningHours),
        (13, _) => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
        (14, _) => Classification::NotAssessed(NotAssessedReason::InvalidInterval),
        (15, _) => Classification::NotAssessed(NotAssessedReason::MissingBaseRate),
        (16, _) => Classification::NotAssessed(NotAssessedReason::MissingPremiumRate),
        (17, _) => Classification::NotAssessed(NotAssessedReason::MissingPreviousRate),
        (18, _) => Classification::NotAssessed(NotAssessedReason::MissingCurrentRate),
        _ => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    }
}

pub open spec fn either_side(delta: i128, threshold: i128) -> bool {
    let (code, amount) = core::threshold_classification_spec(delta, threshold);
    match code {
        0 => amount == delta && delta > 0 && delta >= threshold,
        1 => amount == delta && (delta <= 0 || delta < threshold),
        _ => false,
    }
}

}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExtendedSupportPremium,
    PreviousGenerationDelta,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyDescriptor {
    pub id: CheckId,
    pub finding_rule_id: &'static [u8],
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const POLICY_TABLE: [PolicyDescriptor; 2] = [
    PolicyDescriptor {
        id: CheckId::ExtendedSupportPremium,
        finding_rule_id: b"wrds06.extended_support_premium",
        eligible_kind: "AWS::RDS::DBInstance",
        aws_source: "Observed RDS engine-support window and exact Amazon RDS hourly offers",
        units: "USD microdollars per instance-hour × evidenced running hours",
        signal: "Engine remains in extended support throughout the observed interval",
        threshold: "Positive premium component >= caller's USD-microdollar threshold",
        lookback: "Required observed interval; running hours cannot exceed its duration",
        exclusions: "Other resource kinds, missing intervals, unresolved base or premium rates",
        remediation: "Upgrade the engine; claim only the premium component, never cleanup",
    },
    PolicyDescriptor {
        id: CheckId::PreviousGenerationDelta,
        finding_rule_id: b"wrds06.previous_generation_delta",
        eligible_kind: "AWS::RDS::DBInstance",
        aws_source: "Observed deployed RDS instance class and exact previous/current Amazon RDS offers",
        units: "USD microdollars per instance-hour × evidenced running hours",
        signal: "Deployed instance class is observed as previous-generation",
        threshold: "Positive previous/current rate spread >= caller's USD-microdollar threshold",
        lookback: "Required observed interval; running hours cannot exceed its duration",
        exclusions: "Other resource kinds, current/unknown class, unresolved rates or interval",
        remediation: "Migrate to the resolved current-generation class; never claim cleanup",
    },
];

#[cfg(not(inventory_verus))]
impl CheckId {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ExtendedSupportPremium => "wrds06.extended_support_premium",
            CheckId::PreviousGenerationDelta => "wrds06.previous_generation_delta",
        }
    }

    #[must_use]
    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::ExtendedSupportPremium => b"wrds06.extended_support_premium",
            CheckId::PreviousGenerationDelta => b"wrds06.previous_generation_delta",
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenerationClass {
    Current,
    Previous,
    Unknown,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsEvidence {
    pub lookback_hours: Option<i128>,
    pub observed_running_hours: Option<i128>,
    pub extended_support_observed: bool,
    pub generation_class: GenerationClass,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ClassRates {
    pub base_rate_per_hour: Option<i128>,
    pub premium_rate_per_hour: Option<i128>,
    pub previous_rate_per_hour: Option<i128>,
    pub current_rate_per_hour: Option<i128>,
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl ClassRates {
    #[must_use]
    pub const fn fully_proven() -> Self {
        Self {
            base_rate_per_hour: Some(2_400_000),
            premium_rate_per_hour: Some(600_000),
            previous_rate_per_hour: Some(3_000_000),
            current_rate_per_hour: Some(1_200_000),
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingRunningHours,
    MissingLookbackHours,
    InvalidInterval,
    MissingBaseRate,
    MissingPremiumRate,
    MissingPreviousRate,
    MissingCurrentRate,
    ArithmeticOverflow,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    match core::threshold_classification(delta, threshold) {
        (0, amount) => Classification::Priced {
            monthly_savings: amount,
        },
        (_, amount) => Classification::BelowThreshold { delta: amount },
    }
}

#[cfg(not(inventory_verus))]
pub fn extended_support_premium_delta(
    hours: i128,
    premium_rate: i128,
) -> Result<i128, NotAssessedReason> {
    core::checked_product(hours, premium_rate).ok_or(NotAssessedReason::ArithmeticOverflow)
}

#[cfg(not(inventory_verus))]
pub fn previous_generation_delta(
    hours: i128,
    previous_rate: i128,
    current_rate: i128,
) -> Result<i128, NotAssessedReason> {
    core::checked_spread_product(hours, previous_rate, current_rate)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@check_id], evidence: RdsEvidence[@e], rates: ClassRates[@rates], threshold: i128) -> {v: core::ClassificationInput |
    v.check == if check_id == CheckId::ExtendedSupportPremium { 0 } else { 1 }
    && v.has_lookback == e.lookback_hours.is_some()
    && v.lookback_hours == match e.lookback_hours {
        Some(value) => value,
        None => 0,
    }
    && v.has_running == e.observed_running_hours.is_some()
    && v.running_hours == match e.observed_running_hours {
        Some(value) => value,
        None => 0,
    }
    && v.extended == e.extended_support_observed
    && v.generation == match e.generation_class {
        GenerationClass::Current => 0,
        GenerationClass::Previous => 1,
        GenerationClass::Unknown => 2,
    }
    && v.has_base == rates.base_rate_per_hour.is_some()
    && v.base_rate == match rates.base_rate_per_hour {
        Some(value) => value,
        None => 0,
    }
    && v.has_premium == rates.premium_rate_per_hour.is_some()
    && v.premium_rate == match rates.premium_rate_per_hour {
        Some(value) => value,
        None => 0,
    }
    && v.has_previous == rates.previous_rate_per_hour.is_some()
    && v.previous_rate == match rates.previous_rate_per_hour {
        Some(value) => value,
        None => 0,
    }
    && v.has_current == rates.current_rate_per_hour.is_some()
    && v.current_rate == match rates.current_rate_per_hour {
        Some(value) => value,
        None => 0,
    }
    && v.threshold == threshold
} ))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.check == if check == CheckId::ExtendedSupportPremium { 0u8 } else { 1u8 },
    result.has_lookback == evidence.lookback_hours.is_some(),
    result.lookback_hours == match evidence.lookback_hours {
        Some(value) => value,
        None => 0,
    },
    result.has_running == evidence.observed_running_hours.is_some(),
    result.running_hours == match evidence.observed_running_hours {
        Some(value) => value,
        None => 0,
    },
    result.extended == evidence.extended_support_observed,
    result.generation == match evidence.generation_class {
        GenerationClass::Current => 0u8,
        GenerationClass::Previous => 1u8,
        GenerationClass::Unknown => 2u8,
    },
    result.has_base == rates.base_rate_per_hour.is_some(),
    result.base_rate == match rates.base_rate_per_hour {
        Some(value) => value,
        None => 0,
    },
    result.has_premium == rates.premium_rate_per_hour.is_some(),
    result.premium_rate == match rates.premium_rate_per_hour {
        Some(value) => value,
        None => 0,
    },
    result.has_previous == rates.previous_rate_per_hour.is_some(),
    result.previous_rate == match rates.previous_rate_per_hour {
        Some(value) => value,
        None => 0,
    },
    result.has_current == rates.current_rate_per_hour.is_some(),
    result.current_rate == match rates.current_rate_per_hour {
        Some(value) => value,
        None => 0,
    },
    result.threshold == threshold,
))]
#[must_use]
pub fn core_classification_input(
    check: CheckId,
    evidence: RdsEvidence,
    rates: ClassRates,
    threshold: i128,
) -> core::ClassificationInput {
    core::ClassificationInput {
        check: match check {
            CheckId::ExtendedSupportPremium => 0,
            CheckId::PreviousGenerationDelta => 1,
        },
        has_lookback: evidence.lookback_hours.is_some(),
        lookback_hours: evidence.lookback_hours.unwrap_or(0),
        has_running: evidence.observed_running_hours.is_some(),
        running_hours: evidence.observed_running_hours.unwrap_or(0),
        extended: evidence.extended_support_observed,
        generation: match evidence.generation_class {
            GenerationClass::Current => 0,
            GenerationClass::Previous => 1,
            GenerationClass::Unknown => 2,
        },
        has_base: rates.base_rate_per_hour.is_some(),
        base_rate: rates.base_rate_per_hour.unwrap_or(0),
        has_premium: rates.premium_rate_per_hour.is_some(),
        premium_rate: rates.premium_rate_per_hour.unwrap_or(0),
        has_previous: rates.previous_rate_per_hour.is_some(),
        previous_rate: rates.previous_rate_per_hour.unwrap_or(0),
        has_current: rates.current_rate_per_hour.is_some(),
        current_rate: rates.current_rate_per_hour.unwrap_or(0),
        threshold,
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn classify(
    check: CheckId,
    e: RdsEvidence,
    rates: ClassRates,
    threshold: i128,
) -> Classification {
    let (code, amount) =
        core::classify_values(core_classification_input(check, e, rates, threshold));
    match code {
        0 => Classification::Priced {
            monthly_savings: amount,
        },
        1 => Classification::BelowThreshold { delta: amount },
        2 => Classification::NotEligible,
        10 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        11 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
        12 => Classification::NotAssessed(NotAssessedReason::MissingRunningHours),
        13 => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
        14 => Classification::NotAssessed(NotAssessedReason::InvalidInterval),
        15 => Classification::NotAssessed(NotAssessedReason::MissingBaseRate),
        16 => Classification::NotAssessed(NotAssessedReason::MissingPremiumRate),
        17 => Classification::NotAssessed(NotAssessedReason::MissingPreviousRate),
        18 => Classification::NotAssessed(NotAssessedReason::MissingCurrentRate),
        _ => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    }
}

#[cfg(not(inventory_verus))]
#[path = "wrds06/consumer.rs"]
pub mod consumer;

#[cfg(test)]
#[path = "wrds06/consumer_tests.rs"]
mod consumer_tests;

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLD: i128 = 100;

    fn evidence(
        running: Option<i128>,
        lookback: Option<i128>,
        extended: bool,
        class: GenerationClass,
    ) -> RdsEvidence {
        RdsEvidence {
            lookback_hours: lookback,
            observed_running_hours: running,
            extended_support_observed: extended,
            generation_class: class,
        }
    }

    fn deployed(extended: bool, class: GenerationClass) -> RdsEvidence {
        evidence(Some(720), Some(720), extended, class)
    }

    fn rates() -> ClassRates {
        ClassRates {
            base_rate_per_hour: Some(2_400_000),
            premium_rate_per_hour: Some(600_000),
            previous_rate_per_hour: Some(3_000_000),
            current_rate_per_hour: Some(1_200_000),
        }
    }

    #[test]
    fn extended_support_premium_priced_when_delta_meets_threshold() {
        let c = classify(
            CheckId::ExtendedSupportPremium,
            deployed(true, GenerationClass::Current),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 43_200
            }
        );
    }

    #[test]
    fn previous_generation_priced_when_delta_meets_threshold() {
        let c = classify(
            CheckId::PreviousGenerationDelta,
            deployed(false, GenerationClass::Previous),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 129_600
            }
        );
    }

    #[test]
    fn current_generation_is_not_eligible_for_previous_check() {
        let c = classify(
            CheckId::PreviousGenerationDelta,
            deployed(false, GenerationClass::Current),
            rates(),
            THRESHOLD,
        );
        assert_eq!(c, Classification::NotEligible);
    }

    #[test]
    fn unobserved_class_is_not_eligible_never_current_by_default() {
        let c = classify(
            CheckId::PreviousGenerationDelta,
            deployed(false, GenerationClass::Unknown),
            rates(),
            THRESHOLD,
        );
        assert_eq!(c, Classification::NotEligible);
    }

    #[test]
    fn without_extended_support_window_is_not_eligible_for_premium_check() {
        let c = classify(
            CheckId::ExtendedSupportPremium,
            deployed(false, GenerationClass::Previous),
            rates(),
            THRESHOLD,
        );
        assert_eq!(c, Classification::NotEligible);
    }

    #[test]
    fn each_check_is_independent_and_single() {
        let both = deployed(true, GenerationClass::Previous);
        let a = classify(CheckId::ExtendedSupportPremium, both, rates(), THRESHOLD);
        let b = classify(CheckId::PreviousGenerationDelta, both, rates(), THRESHOLD);
        assert_eq!(
            a,
            Classification::Priced {
                monthly_savings: 43_200
            }
        );
        assert_eq!(
            b,
            Classification::Priced {
                monthly_savings: 129_600
            }
        );
    }

    #[test]
    fn threshold_exact_equality_flags() {
        let e = evidence(Some(2), Some(720), true, GenerationClass::Current);
        let c = classify(CheckId::ExtendedSupportPremium, e, rates(), 120);
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 120
            }
        );
    }

    #[test]
    fn threshold_one_below_does_not_flag() {
        let e = evidence(Some(2), Some(720), true, GenerationClass::Current);
        let c = classify(CheckId::ExtendedSupportPremium, e, rates(), 121);
        assert_eq!(c, Classification::BelowThreshold { delta: 120 });
    }

    #[test]
    fn threshold_one_above_flags() {
        let c = classify(
            CheckId::PreviousGenerationDelta,
            deployed(false, GenerationClass::Previous),
            rates(),
            129_599,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 129_600
            }
        );
    }

    #[test]
    fn missing_running_hours_is_not_assessed_not_zero() {
        let e = evidence(None, Some(720), true, GenerationClass::Current);
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, e, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingRunningHours)
        );
    }

    #[test]
    fn missing_lookback_with_running_hours_is_not_assessed() {
        let e = evidence(Some(720), None, true, GenerationClass::Previous);
        assert_eq!(
            classify(CheckId::PreviousGenerationDelta, e, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
        );
    }

    #[test]
    fn zero_lookback_is_not_assessed_before_pricing() {
        let e = evidence(Some(0), Some(0), true, GenerationClass::Previous);
        let unresolved = ClassRates {
            previous_rate_per_hour: None,
            ..rates()
        };
        assert_eq!(
            classify(CheckId::PreviousGenerationDelta, e, unresolved, THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InvalidInterval)
        );
    }

    #[test]
    fn running_hours_exceeding_lookback_is_invalid_interval() {
        let e = evidence(Some(800), Some(720), true, GenerationClass::Current);
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, e, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InvalidInterval)
        );
    }

    #[test]
    fn negative_running_hours_is_invalid_quantity() {
        let e = evidence(Some(-1), Some(720), true, GenerationClass::Current);
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, e, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_lookback_is_invalid_quantity() {
        let e = evidence(Some(1), Some(-720), true, GenerationClass::Previous);
        assert_eq!(
            classify(CheckId::PreviousGenerationDelta, e, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn missing_premium_rate_is_not_assessed() {
        let r = ClassRates {
            premium_rate_per_hour: None,
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                deployed(true, GenerationClass::Current),
                r,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingPremiumRate)
        );
    }

    #[test]
    fn missing_base_rate_is_not_assessed() {
        let r = ClassRates {
            base_rate_per_hour: None,
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                deployed(true, GenerationClass::Current),
                r,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingBaseRate)
        );
    }

    #[test]
    fn missing_previous_rate_is_not_assessed() {
        let r = ClassRates {
            previous_rate_per_hour: None,
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::PreviousGenerationDelta,
                deployed(false, GenerationClass::Previous),
                r,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingPreviousRate)
        );
    }

    #[test]
    fn missing_current_rate_is_not_assessed() {
        let r = ClassRates {
            current_rate_per_hour: None,
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::PreviousGenerationDelta,
                deployed(false, GenerationClass::Previous),
                r,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingCurrentRate)
        );
    }

    #[test]
    fn negative_rates_are_invalid_rate_not_savings() {
        let r = ClassRates {
            premium_rate_per_hour: Some(-600_000),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                deployed(true, GenerationClass::Current),
                r,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
        let next_r = ClassRates {
            current_rate_per_hour: Some(-1_200_000),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::PreviousGenerationDelta,
                deployed(false, GenerationClass::Previous),
                next_r,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn overflow_is_not_assessed_not_panicked() {
        let e = evidence(
            Some(i128::MAX),
            Some(i128::MAX),
            true,
            GenerationClass::Current,
        );
        let r = ClassRates {
            premium_rate_per_hour: Some(i128::MAX),
            ..rates()
        };
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, e, r, THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
        let next_r = ClassRates {
            previous_rate_per_hour: Some(i128::MAX),
            current_rate_per_hour: Some(0),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::PreviousGenerationDelta,
                deployed(false, GenerationClass::Previous),
                next_r,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn invalid_quantities_gate_before_eligibility() {
        let e = evidence(Some(-1), Some(720), false, GenerationClass::Current);
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, e, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn duplicate_evidence_classifies_identically() {
        let e = deployed(true, GenerationClass::Current);
        let first = classify(CheckId::ExtendedSupportPremium, e, rates(), THRESHOLD);
        let second = classify(CheckId::ExtendedSupportPremium, e, rates(), THRESHOLD);
        assert_eq!(first, second);
    }

    #[test]
    fn non_positive_threshold_never_prices_zero_or_loss() {
        let r = ClassRates {
            previous_rate_per_hour: Some(1_200_000),
            current_rate_per_hour: Some(3_000_000),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::PreviousGenerationDelta,
                deployed(false, GenerationClass::Previous),
                r,
                -1_000_000
            ),
            Classification::BelowThreshold { delta: -129_600 }
        );
        assert_eq!(
            threshold_classification(0, 0),
            Classification::BelowThreshold { delta: 0 }
        );
        assert_eq!(
            threshold_classification(1, 0),
            Classification::Priced { monthly_savings: 1 }
        );
    }

    #[test]
    fn fractional_micro_rate_is_priced_and_truncated_once() {
        let r = ClassRates {
            premium_rate_per_hour: Some(10_123_456_789),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                deployed(true, GenerationClass::Current),
                r,
                THRESHOLD,
            ),
            Classification::Priced {
                monthly_savings: 728_888_888
            }
        );
        let loss = ClassRates {
            previous_rate_per_hour: Some(1_000_000_001),
            current_rate_per_hour: Some(1_000_000_000),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::PreviousGenerationDelta,
                deployed(false, GenerationClass::Previous),
                loss,
                THRESHOLD,
            ),
            Classification::BelowThreshold { delta: 0 }
        );
        let spread = ClassRates {
            previous_rate_per_hour: Some(10_123_456_789),
            current_rate_per_hour: Some(8_000_000_000),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::PreviousGenerationDelta,
                deployed(false, GenerationClass::Previous),
                spread,
                THRESHOLD,
            ),
            Classification::Priced {
                monthly_savings: 152_888_888
            }
        );
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::ExtendedSupportPremium.as_str(),
            "wrds06.extended_support_premium"
        );
        assert_eq!(
            CheckId::PreviousGenerationDelta.as_str(),
            "wrds06.previous_generation_delta"
        );
        assert_eq!(
            CheckId::ExtendedSupportPremium.finding_rule_id(),
            b"wrds06.extended_support_premium"
        );
        assert_eq!(
            CheckId::PreviousGenerationDelta.finding_rule_id(),
            b"wrds06.previous_generation_delta"
        );
    }
}
