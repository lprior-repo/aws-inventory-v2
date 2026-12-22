//! wrds06 — RDS extended-support premium and previous-generation price delta.
//!
//! Two stable policy slices, each with its own ID:
//!
//! - `wrds06.extended_support_premium`: a deployed RDS instance runs inside its
//!   engine-version extended-support window, so the extended-support premium
//!   rate applies on top of the ordinary instance rate. The priced component is
//!   the premium the instance pays over its own base rate for the proven
//!   instance-hours in the observation window.
//!
//! - `wrds06.previous_generation_delta`: a deployed RDS instance runs a
//!   previous-generation instance class whose per-instance-hour rate exceeds the
//!   current-generation class it can be migrated to. The priced component is
//!   the monthly delta between the two resolved rates for the proven hours.
//!
//! Pure, deterministic, table-driven; no I/O. Rates arrive as resolved
//! evidence (in USD microdollars per hour) joined on proven quantities only.
//! Every hygiene flag (support window observed, previous-generation class
//! observed) is an eligibility signal, never a billing claim: without a proven
//! base rate and a proven premium/current rate for the exact ID, the outcome
//! is [`Classification::NotAssessed`], never a zero, a negative or a savings
//! claim.
//!
//! Each check ID is isolated: a database only ever matches the check whose
//! adverse condition it actually satisfies, and only its own evidence and
//! priced component are emitted.
//!
//! | ID | Eligible kind | AWS evidence source | Unit | Evidenced signal | Lookback | Exclusions | Remediation |
//! |---|---|---|---|---|---|---|---|
//! | extended support premium | `AWS::RDS::DBInstance` | RDS instance/engine observation plus exact Amazon RDS offer | USD microdollars per instance-hour; proven running hours | Extended-support window observed throughout the run | Caller-supplied observation window; running hours must be within it | Outside the window, wrong kind/scope, or unresolved base/premium rate | Upgrade the engine; price only the premium component |
//! | previous-generation delta | `AWS::RDS::DBInstance` | RDS instance-class observation plus exact Amazon RDS offers | USD microdollars per instance-hour; proven running hours | Deployed class observed as previous-generation | Caller-supplied observation window; running hours must be within it | Current/unknown class, wrong kind/scope, or unresolved previous/current rate | Migrate to the resolved current-generation class; price only the rate delta |
//!
//! The monthly threshold is an explicit caller input in USD microdollars.
//! These policies emit upgrade/migration savings, never cleanup guidance;
//! deletion protection and backup retention therefore cannot turn either ID
//! into a cleanup recommendation.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wrds06/core.rs"]
mod core;
#[cfg(inventory_verus)]
pub use core::{classify as classify_exec, classify_spec as classify_core_spec};
#[path = "wrds06/flux_core.rs"]
mod flux_core;

// =====================================================================
// Verus-native definitions. Types and the pure core live inside `verus!` so
// Verus derives PartialEq/Eq structurally and reduces concrete equality on the
// witnesses in specs/verus/proofAiwds06.rs.
// =====================================================================
#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExtendedSupportPremium,
    PreviousGenerationDelta,
}

impl CheckId {
    /// Stable registration key; never renumbered.
    pub open spec fn as_str(self) -> Seq<char> {
        match self {
            CheckId::ExtendedSupportPremium => "wrds06.extended_support_premium"@,
            CheckId::PreviousGenerationDelta => "wrds06.previous_generation_delta"@,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenerationClass {
    /// Current-generation class eligible for the migration target rate.
    Current,
    /// Previous-generation class paying the legacy rate.
    Previous,
    /// Class not observed — the previous-generation check cannot match.
    Unknown,
}

/// Per-database evidence. Absence means unknown, never zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsEvidence {
    /// Proven observation window length in hours; the lookback.
    pub lookback_hours: Option<i128>,
    /// Proven hours the instance ran in the window.
    pub observed_running_hours: Option<i128>,
    /// Extended-support window actually observed over the run.
    pub extended_support_observed: bool,
    /// Observed engine-generation class of the deployed instance.
    pub generation_class: GenerationClass,
}

/// Resolved rates, each in USD microdollars per hour. `None` means the rate
/// was not resolved for the exact ID — the affected check is then
/// not-assessed rather than priced at a guess.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ClassRates {
    /// Ordinary instance rate for the deployed class (premium base).
    pub base_rate_per_hour: Option<i128>,
    /// Extended-support premium rate on top of the base rate.
    pub premium_rate_per_hour: Option<i128>,
    /// Previous-generation instance rate currently paid.
    pub previous_rate_per_hour: Option<i128>,
    /// Current-generation instance rate after migration.
    pub current_rate_per_hour: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// A proven quantity is negative.
    InvalidQuantity,
    /// A resolved rate is negative.
    InvalidRate,
    /// Running hours were not observed.
    MissingRunningHours,
    /// The observation window (lookback) was not observed.
    MissingLookbackHours,
    /// Running hours exceed the observation window.
    InvalidInterval,
    /// The base instance rate was not resolved.
    MissingBaseRate,
    /// The extended-support premium rate was not resolved.
    MissingPremiumRate,
    /// The previous-generation rate was not resolved.
    MissingPreviousRate,
    /// The current-generation rate was not resolved.
    MissingCurrentRate,
    /// A required multiply/subtract would overflow.
    ArithmeticOverflow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings from the proven delta.
    Priced { monthly_savings: i128 },
    /// Delta computed but strictly below the flag threshold.
    BelowThreshold { delta: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// The database does not satisfy this check's adverse condition.
    NotEligible,
}

/// `None` or a non-negative value.
pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

/// All quantities proven and consistent: running hours cannot exceed the
/// observation window.
pub open spec fn quantities_valid(e: RdsEvidence) -> bool {
    opt_nonneg(e.observed_running_hours)
        && opt_nonneg(e.lookback_hours)
        && match (e.observed_running_hours, e.lookback_hours) {
            (Some(running), Some(lookback)) => running <= lookback,
            _ => true,
        }
}

/// Every resolved rate must be non-negative.
pub open spec fn rates_valid(rates: ClassRates) -> bool {
    opt_nonneg(rates.base_rate_per_hour)
        && opt_nonneg(rates.premium_rate_per_hour)
        && opt_nonneg(rates.previous_rate_per_hour)
        && opt_nonneg(rates.current_rate_per_hour)
}

/// Extended-support premium eligibility: the premium window was actually
/// observed over the run (a hygiene flag alone is never a claim).
pub open spec fn premium_eligible(e: RdsEvidence) -> bool {
    e.extended_support_observed
}

/// Previous-generation eligibility: the deployed class is actually
/// previous-generation.
pub open spec fn previous_generation_eligible(e: RdsEvidence) -> bool {
    e.generation_class == GenerationClass::Previous
}

/// Shared threshold decision mapped into the Verus-facing domain type.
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

/// The shared threshold decision preserves the priced/below-threshold invariant.
    pub open spec fn either_side(delta: i128, threshold: i128) -> bool {
    let (code, amount) = core::threshold_classification_spec(delta, threshold);
    match code {
        0 => amount == delta && delta > 0 && delta >= threshold,
        1 => amount == delta && (delta <= 0 || delta < threshold),
        _ => false,
    }
}

} // verus!

// =====================================================================
// Cargo-native definitions (mirror the verus versions above).
// =====================================================================

/// Stable check IDs — one per RDS policy slice.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Deployed instance inside the extended-support window paying the premium.
    ExtendedSupportPremium,
    /// Deployed previous-generation class whose rate exceeds the current class.
    PreviousGenerationDelta,
}

/// Reviewable, stable policy contract for each independent RDS savings check.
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

/// The single reviewable policy table. Rates and evidence are resolved from
/// runtime findings and offers; the descriptors are policy, not billing data.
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
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ExtendedSupportPremium => "wrds06.extended_support_premium",
            CheckId::PreviousGenerationDelta => "wrds06.previous_generation_delta",
        }
    }

    /// Stable finding rule ID; never renumbered.
    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::ExtendedSupportPremium => b"wrds06.extended_support_premium",
            CheckId::PreviousGenerationDelta => b"wrds06.previous_generation_delta",
        }
    }
}

/// Observed engine-generation class of the deployed instance.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenerationClass {
    Current,
    Previous,
    /// Class not observed — the previous-generation check cannot match, and
    /// absence is not proof of current generation.
    Unknown,
}

/// Per-database evidence. Absence means unknown, never zero.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsEvidence {
    /// Proven observation window length in hours; the lookback.
    pub lookback_hours: Option<i128>,
    /// Proven hours the instance ran in the window.
    pub observed_running_hours: Option<i128>,
    /// Extended-support window actually observed over the run.
    pub extended_support_observed: bool,
    /// Observed engine-generation class of the deployed instance.
    pub generation_class: GenerationClass,
}

/// Resolved rates, each in USD microdollars per hour. `None` means the rate
/// was not resolved for the exact ID — the affected check is then
/// not-assessed rather than priced at a guess.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ClassRates {
    /// Ordinary instance rate for the deployed class (premium base).
    pub base_rate_per_hour: Option<i128>,
    /// Extended-support premium rate on top of the base rate.
    pub premium_rate_per_hour: Option<i128>,
    /// Previous-generation instance rate currently paid.
    pub previous_rate_per_hour: Option<i128>,
    /// Current-generation instance rate after migration.
    pub current_rate_per_hour: Option<i128>,
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl ClassRates {
    /// Synthetic fixture: all four rates resolved with placeholder values. Test
    /// and proof builds only; production callers must supply resolved rates.
    pub const fn fully_proven() -> Self {
        Self {
            base_rate_per_hour: Some(240),
            premium_rate_per_hour: Some(60),
            previous_rate_per_hour: Some(300),
            current_rate_per_hour: Some(120),
        }
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// A proven quantity is negative.
    InvalidQuantity,
    /// A resolved rate is negative.
    InvalidRate,
    /// Running hours were not observed.
    MissingRunningHours,
    /// The observation window (lookback) was not observed.
    MissingLookbackHours,
    /// Running hours exceed the observation window.
    InvalidInterval,
    /// The base instance rate was not resolved.
    MissingBaseRate,
    /// The extended-support premium rate was not resolved.
    MissingPremiumRate,
    /// The previous-generation rate was not resolved.
    MissingPreviousRate,
    /// The current-generation rate was not resolved.
    MissingCurrentRate,
    /// A required multiply/subtract would overflow i128.
    ArithmeticOverflow,
}

/// The outcome for one (check, database) pair.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings from the proven delta.
    Priced { monthly_savings: i128 },
    /// Delta computed but strictly below the flag threshold.
    BelowThreshold { delta: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// The database does not satisfy this check's adverse condition.
    NotEligible,
}

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero or a loss into a
/// savings claim.
#[cfg(not(inventory_verus))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    match core::threshold_classification(delta, threshold) {
        (0, amount) => Classification::Priced {
            monthly_savings: amount,
        },
        (_, amount) => Classification::BelowThreshold { delta: amount },
    }
}

/// Extended-support premium monthly delta = proven running hours × premium
/// rate. The base rate must also be resolved: without it the premium itself is
/// unproven context, not a priced component.
#[cfg(not(inventory_verus))]
pub fn extended_support_premium_delta(
    hours: i128,
    premium_rate: i128,
) -> Result<i128, NotAssessedReason> {
    core::checked_product(hours, premium_rate).ok_or(NotAssessedReason::ArithmeticOverflow)
}

/// Previous-generation monthly delta = proven hours × (previous rate −
/// current rate).
#[cfg(not(inventory_verus))]
pub fn previous_generation_delta(
    hours: i128,
    previous_rate: i128,
    current_rate: i128,
) -> Result<i128, NotAssessedReason> {
    core::checked_spread_product(hours, previous_rate, current_rate)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

/// Classify one database against one check. Returns `NotEligible` when the
/// database does not satisfy the check's adverse condition, `NotAssessed` when
/// required evidence or a rate is missing, otherwise the threshold comparison
/// decides `Priced` vs `BelowThreshold`.
#[cfg(not(inventory_verus))]
pub fn classify(
    check: CheckId,
    e: RdsEvidence,
    rates: ClassRates,
    threshold: i128,
) -> Classification {
    let (code, amount) = core::classify_values(
        match check {
            CheckId::ExtendedSupportPremium => 0,
            CheckId::PreviousGenerationDelta => 1,
        },
        e.lookback_hours.is_some(),
        e.lookback_hours.unwrap_or(0),
        e.observed_running_hours.is_some(),
        e.observed_running_hours.unwrap_or(0),
        e.extended_support_observed,
        match e.generation_class {
            GenerationClass::Current => 0,
            GenerationClass::Previous => 1,
            GenerationClass::Unknown => 2,
        },
        rates.base_rate_per_hour.is_some(),
        rates.base_rate_per_hour.unwrap_or(0),
        rates.premium_rate_per_hour.is_some(),
        rates.premium_rate_per_hour.unwrap_or(0),
        rates.previous_rate_per_hour.is_some(),
        rates.previous_rate_per_hour.unwrap_or(0),
        rates.current_rate_per_hour.is_some(),
        rates.current_rate_per_hour.unwrap_or(0),
        threshold,
    );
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
            base_rate_per_hour: Some(240),
            premium_rate_per_hour: Some(60),
            previous_rate_per_hour: Some(300),
            current_rate_per_hour: Some(120),
        }
    }

    // ---- extended-support premium happy path ----

    #[test]
    fn extended_support_premium_priced_when_delta_meets_threshold() {
        // 720 h @60 micros/h premium = 43,200 >= 100.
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

    // ---- previous-generation happy path ----

    #[test]
    fn previous_generation_priced_when_delta_meets_threshold() {
        // 720 h × (300 - 120) = 129,600 >= 100.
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

    // ---- eligibility isolation: one ID per adverse condition ----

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
        // A premium-window previous-generation instance prices under its own ID
        // only; each adverse case yields exactly one priced classification.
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

    // ---- threshold exactness on both sides ----

    #[test]
    fn threshold_exact_equality_flags() {
        // 2 h × 60 = 120 >= 120.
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
        // 2 h × 60 = 120 < 121.
        let e = evidence(Some(2), Some(720), true, GenerationClass::Current);
        let c = classify(CheckId::ExtendedSupportPremium, e, rates(), 121);
        assert_eq!(c, Classification::BelowThreshold { delta: 120 });
    }

    #[test]
    fn threshold_one_above_flags() {
        // 720 h × (300-120) = 129,600 >= 129,599.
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

    // ---- not-assessed gating: adverse cases, never zeros ----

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
        // The interval half is unproven: the running total alone cannot bound it.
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
        // Without the base rate the premium context is not a proven priced
        // component: no billing claim from the hygiene flag.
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
            premium_rate_per_hour: Some(-60),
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
        let r = ClassRates {
            current_rate_per_hour: Some(-120),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::PreviousGenerationDelta,
                deployed(false, GenerationClass::Previous),
                r,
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
        let r = ClassRates {
            previous_rate_per_hour: Some(i128::MAX),
            current_rate_per_hour: Some(i128::MIN),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::PreviousGenerationDelta,
                deployed(false, GenerationClass::Previous),
                r,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    // ---- quantity gating applies before eligibility ----

    #[test]
    fn invalid_quantities_gate_before_eligibility() {
        let e = evidence(Some(-1), Some(720), false, GenerationClass::Current);
        // Not eligible for premium, but the bad interval still wins.
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, e, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    // ---- no double counting / duplicate evidence ----

    #[test]
    fn duplicate_evidence_classifies_identically() {
        // The same proven evidence fed twice produces the same single result —
        // deduplication is the caller's registry concern; classification is
        // pure and identical per subject and ID.
        let e = deployed(true, GenerationClass::Current);
        let first = classify(CheckId::ExtendedSupportPremium, e, rates(), THRESHOLD);
        let second = classify(CheckId::ExtendedSupportPremium, e, rates(), THRESHOLD);
        assert_eq!(first, second);
    }

    // ---- non-positive threshold never prices zero or loss ----

    #[test]
    fn non_positive_threshold_never_prices_zero_or_loss() {
        // Previous rate below current rate: migrating is a loss, delta negative.
        let r = ClassRates {
            previous_rate_per_hour: Some(120),
            current_rate_per_hour: Some(300),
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

    // ---- stable IDs ----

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

#[cfg(kani)]
mod kani_proofs;
