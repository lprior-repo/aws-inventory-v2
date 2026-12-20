#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wrds06.rs"]
mod wrds06;

use vstd::prelude::*;
use wrds06::*;

verus! {

pub open spec fn some_hours(hours: i128) -> Option<i128> {
    Some(hours)
}

/// Fully resolved fixture rates (USD microdollars per hour), mirroring cargo
/// `ClassRates::fully_proven`.
pub open spec fn rates_all() -> ClassRates {
    ClassRates {
        base_rate_per_hour: Some(240),
        premium_rate_per_hour: Some(60),
        previous_rate_per_hour: Some(300),
        current_rate_per_hour: Some(120),
    }
}

pub open spec fn evidence_full(
    running: i128,
    lookback: i128,
    extended: bool,
    class: GenerationClass,
) -> RdsEvidence {
    RdsEvidence {
        lookback_hours: some_hours(lookback),
        observed_running_hours: some_hours(running),
        extended_support_observed: extended,
        generation_class: class,
    }
}

pub open spec fn deployed(extended: bool, class: GenerationClass) -> RdsEvidence {
    evidence_full(720, 720, extended, class)
}

/// Deployed extended-support example: 720 h observed inside its premium window;
/// 60 micros/h => delta 43,200 >= 100 threshold => Priced(43,200), the
/// extended-support ID only.
fn witness_extended_support_priced()
    ensures
        classify(
            CheckId::ExtendedSupportPremium,
            deployed(true, GenerationClass::Current),
            rates_all(),
            100,
        ) == (Classification::Priced { monthly_savings: 43200 }),
{
    let e = deployed(true, GenerationClass::Current);
    assert(quantities_valid(e));
    assert(rates_valid(rates_all()));
    assert(classify(CheckId::ExtendedSupportPremium, e, rates_all(), 100)
        == Classification::Priced { monthly_savings: 43200 });
}

/// Deployed previous-generation example: 720 h at 300 vs 120 micros/h =>
/// delta 129,600 >= 100 threshold => Priced(129,600), the previous-generation
/// ID only.
fn witness_previous_generation_priced()
    ensures
        classify(
            CheckId::PreviousGenerationDelta,
            deployed(false, GenerationClass::Previous),
            rates_all(),
            100,
        ) == (Classification::Priced { monthly_savings: 129600 }),
{
    let e = deployed(false, GenerationClass::Previous);
    assert(quantities_valid(e));
    assert(rates_valid(rates_all()));
    assert(classify(CheckId::PreviousGenerationDelta, e, rates_all(), 100)
        == Classification::Priced { monthly_savings: 129600 });
}

/// Removing a required rate (the premium) makes the extended-support check
/// NotAssessed — no savings claimed, never a zero.
fn witness_missing_premium_not_assessed()
    ensures
        classify(
            CheckId::ExtendedSupportPremium,
            deployed(true, GenerationClass::Current),
            ClassRates {
                base_rate_per_hour: Some(240),
                premium_rate_per_hour: None,
                previous_rate_per_hour: Some(300),
                current_rate_per_hour: Some(120),
            },
            100,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingPremiumRate)),
{
    let e = deployed(true, GenerationClass::Current);
    assert(quantities_valid(e));
    assert(rates_valid(rates_all()));
}

/// Removing the observation interval (lookback) leaves running hours unbounded:
/// NotAssessed with MissingLookbackHours, affected ID unknown, no savings.
pub open spec fn evidence_without_lookback(running: i128) -> RdsEvidence {
    RdsEvidence {
        lookback_hours: None,
        observed_running_hours: some_hours(running),
        extended_support_observed: false,
        generation_class: GenerationClass::Previous,
    }
}

fn witness_missing_lookback_not_assessed()
    ensures
        classify(
            CheckId::PreviousGenerationDelta,
            evidence_without_lookback(720),
            rates_all(),
            100,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)),
{
    let e = evidence_without_lookback(720);
    assert(quantities_valid(e));
    assert(rates_valid(rates_all()));
}

/// A zero-duration observation interval cannot support a rate-derived claim,
/// even when all dimensions happen to resolve to zero.
fn witness_zero_lookback_not_assessed_before_rates()
    ensures
        classify(
            CheckId::PreviousGenerationDelta,
            evidence_full(0, 0, false, GenerationClass::Previous),
            ClassRates {
                base_rate_per_hour: None,
                premium_rate_per_hour: None,
                previous_rate_per_hour: None,
                current_rate_per_hour: None,
            },
            100,
        ) == (Classification::NotAssessed(NotAssessedReason::InvalidInterval)),
{
}

/// Removing the running hours entirely: NotAssessed with MissingRunningHours —
/// an absence is never read as zero hours and zero savings.
fn witness_missing_running_hours_not_assessed()
    ensures
        classify(
            CheckId::ExtendedSupportPremium,
            RdsEvidence {
                lookback_hours: some_hours(720),
                observed_running_hours: None,
                extended_support_observed: true,
                generation_class: GenerationClass::Current,
            },
            rates_all(),
            100,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingRunningHours)),
{
    let e = RdsEvidence {
        lookback_hours: some_hours(720),
        observed_running_hours: None,
        extended_support_observed: true,
        generation_class: GenerationClass::Current,
    };
    assert(quantities_valid(e));
    assert(rates_valid(rates_all()));
}

/// Active counterexample: a current-generation instance (or an unobserved
/// class) run through the previous-generation check is NotEligible, so no
/// savings is fabricated for the wrong condition. An unobserved class is never
/// silently read as current-by-default-with-savings; it simply cannot match.
fn witness_current_generation_not_eligible()
    ensures
        classify(
            CheckId::PreviousGenerationDelta,
            deployed(false, GenerationClass::Current),
            rates_all(),
            100,
        ) == Classification::NotEligible,
        classify(
            CheckId::PreviousGenerationDelta,
            deployed(false, GenerationClass::Unknown),
            rates_all(),
            100,
        ) == Classification::NotEligible,
{
}

/// Active counterexample for the premium ID: no observed extended-support
/// window => NotEligible, the hygiene-flag-only rule.
fn witness_without_window_not_eligible()
    ensures
        classify(
            CheckId::ExtendedSupportPremium,
            deployed(false, GenerationClass::Current),
            rates_all(),
            100,
        ) == Classification::NotEligible,
{
}

/// Core either-side invariant, proven symbolically for every delta/threshold
/// pair: Priced iff delta > 0 and delta >= threshold with savings == delta;
/// BelowThreshold otherwise.
fn witness_threshold_either_side_symbolic()
    ensures forall|delta: i128, threshold: i128| either_side(delta, threshold),
{
    assert forall|delta: i128, threshold: i128| either_side(delta, threshold) by {
        if delta > 0 && delta >= threshold {
            assert(threshold_classification(delta, threshold)
                == (Classification::Priced { monthly_savings: delta }));
        } else {
            assert(threshold_classification(delta, threshold)
                == (Classification::BelowThreshold { delta }));
        }
    }
}

/// Boundary exactness on concrete values: == flags, one below does not.
fn witness_threshold_boundary()
    ensures
        threshold_classification(100, 100)
            == (Classification::Priced { monthly_savings: 100 }),
        threshold_classification(99, 100)
            == (Classification::BelowThreshold { delta: 99 }),
        threshold_classification(101, 100)
            == (Classification::Priced { monthly_savings: 101 }),
{
}

/// A non-positive threshold never turns a zero delta or a loss into a savings
/// claim.
fn witness_non_positive_threshold()
    ensures
        threshold_classification(0, 0) == (Classification::BelowThreshold { delta: 0 }),
        threshold_classification(-5, -100)
            == (Classification::BelowThreshold { delta: -5 }),
{
}

/// Running hours exceeding the observation window is InvalidInterval — the
/// interval scope cannot be shrunk to fabricate a smaller, pricier claim.
fn witness_interval_exceeded_invalid()
    ensures
        classify(
            CheckId::ExtendedSupportPremium,
            evidence_full(800, 720, true, GenerationClass::Current),
            rates_all(),
            100,
        ) == (Classification::NotAssessed(NotAssessedReason::InvalidInterval)),
{
    let e = evidence_full(800, 720, true, GenerationClass::Current);
    assert(!quantities_valid(e));
}

/// Negative rates are InvalidRate, never a savings claim.
fn witness_negative_rate_invalid()
    ensures
        classify(
            CheckId::ExtendedSupportPremium,
            deployed(true, GenerationClass::Current),
            ClassRates {
                premium_rate_per_hour: Some(-60),
                ..rates_all()
            },
            100,
        ) == (Classification::NotAssessed(NotAssessedReason::InvalidRate)),
{
    let r = ClassRates {
        premium_rate_per_hour: Some(-60),
        ..rates_all()
    };
    assert(!rates_valid(r));
}

fn main() {}
}
