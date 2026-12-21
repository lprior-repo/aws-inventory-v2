#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wec208/decision.rs"]
mod wec208_decision;

use vstd::prelude::*;
use wec208_decision::{
    billed_usage_spec, classify_coverage, is_below_threshold, is_unscoped, observed_cost_micros,
    publication_period_matches, validated_billed_hours, CoverageDecision, CoverageFailure,
    CoverageScope, NotAssessedReason,
};

verus! {

/// Constrains the production pure decision core's treatment of coverage scope.
fn deployed_unscoped_ec2_witness() {
    assert(is_unscoped(CoverageScope::Unscoped));
    assert(!is_unscoped(CoverageScope::Unknown));
    assert(!is_unscoped(CoverageScope::SubjectScoped));
}

/// The production threshold core admits 949/1000, but rejects exact 950
/// and the adjacent upper value; no active counterexample is treated as success.
fn exact_threshold_and_adjacent_witness() {
    assert(is_below_threshold(949, 950));
    assert(!is_below_threshold(950, 950));
    assert(!is_below_threshold(951, 950));
}

/// Exercises the same production classification called by `assess` for
/// accepted, adverse, missing-interval, invalid, and threshold inputs.
fn production_classification_witnesses() {
    assert(classify_coverage(CoverageScope::Unscoped, Some(900), Some(720), 720, 950)
        == CoverageDecision::Flagged);
    assert(classify_coverage(CoverageScope::Unknown, Some(900), Some(720), 720, 950)
        == CoverageDecision::NotAssessed(CoverageFailure::MissingCoverageObservation));
    assert(classify_coverage(CoverageScope::SubjectScoped, Some(900), Some(720), 720, 950)
        == CoverageDecision::NotEligible);
    assert(classify_coverage(CoverageScope::Unscoped, None, Some(720), 720, 950)
        == CoverageDecision::NotAssessed(CoverageFailure::MissingCoverageObservation));
    assert(classify_coverage(CoverageScope::Unscoped, Some(900), None, 720, 950)
        == CoverageDecision::NotAssessed(CoverageFailure::MissingLookback));
    assert(classify_coverage(CoverageScope::Unscoped, Some(900), Some(719), 720, 950)
        == CoverageDecision::NotAssessed(CoverageFailure::IncompleteLookback));
    assert(classify_coverage(CoverageScope::Unscoped, Some(1001), Some(720), 720, 950)
        == CoverageDecision::NotAssessed(CoverageFailure::InvalidQuantity));
    assert(classify_coverage(CoverageScope::Unscoped, Some(950), Some(720), 720, 950)
        == CoverageDecision::BelowThreshold);
    assert(classify_coverage(CoverageScope::Unscoped, Some(949), Some(720), 720, 950)
        == CoverageDecision::Flagged);
    assert(classify_coverage(CoverageScope::Unscoped, Some(951), Some(720), 720, 950)
        == CoverageDecision::BelowThreshold);
}

/// The deployed billing dependency check is shared by `assess`: valid exact
/// hours are accepted, while missing period/usage and checked-overflow are
/// distinct adverse outcomes rather than flagged savings.
fn deployed_billing_dependency_witnesses() {
    reveal(billed_usage_spec);
    assert(validated_billed_hours(Some(202612), Some(202612), Some(7_200_000_000_000), true, 720)
        == Ok(7_200_000_000_000));
    assert(validated_billed_hours(None, Some(202612), Some(7_200_000_000_000), true, 720) == Err(
        NotAssessedReason::MissingPeriodBinding,
    ));
    assert(validated_billed_hours(Some(202612), Some(202611), Some(7_200_000_000_000), true, 720)
        == Err(NotAssessedReason::MissingPeriodBinding));
    assert(validated_billed_hours(Some(202612), Some(202612), None, false, 720) == Err(
        NotAssessedReason::MissingBilledUsage,
    ));
    assert(validated_billed_hours(Some(202611), Some(202612), Some(7_200_000_000_000), true, 720)
        == Err(NotAssessedReason::MissingPeriodBinding));
    assert(validated_billed_hours(Some(202612), Some(202612), Some(7_200_000_000_000), false, 720)
        == Err(NotAssessedReason::InvalidQuantity));
    assert(validated_billed_hours(Some(202612), Some(202612), Some(-1), true, 720) == Err(
        NotAssessedReason::InvalidQuantity,
    ));
    assert(validated_billed_hours(Some(202612), Some(202612), Some(0), true, i128::MAX) == Err(
        NotAssessedReason::ArithmeticOverflow,
    ));
    assert(observed_cost_micros(1_440_000_000_000) == Some(144_000_000));
    assert(publication_period_matches(Some(202612), 202612));
    assert(!publication_period_matches(Some(202612), 202611));
    assert(publication_period_matches(None, 202611));
}

} // verus!
