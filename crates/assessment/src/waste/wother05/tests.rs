//! Tests for the wother05 waste classification and its report consumer.

use super::{
    AssessmentInput, CheckId, Classification, MAX_ITEMS, MAX_SUBJECT_BYTES, NotAssessedReason,
    OtherError, OtherEvidence, Protection, ResourceKind, UnitRate, classify, definition, evaluate,
    priced, scope_reason, scope_value,
};
use proptest::{prelude::*, test_runner::TestCaseError};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub(super) const DMS_RATE: i128 = 12;
pub(super) const THRESHOLD: i128 = 100;
pub(super) const DMS_SOURCE: &str = "AWS::DMS::ReplicationInstance";

pub(super) fn rate_for(check: CheckId) -> UnitRate {
    match check {
        CheckId::UnusedDmsInstance => UnitRate::test_rate(check, Some(DMS_RATE)),
        CheckId::StaleCodepipeline => UnitRate::unresolved(check),
    }
}

pub(super) fn missing_rate(check: CheckId) -> UnitRate {
    UnitRate::unresolved(check)
}

pub(super) fn dms_evidence(dependents: i128, idle_days: i128, billed_hours: i128) -> OtherEvidence {
    OtherEvidence {
        resource_kind: ResourceKind::DmsReplicationInstance,
        dependents: Some(dependents),
        executions_in_lookback: None,
        last_activity_days_ago: Some(idle_days),
        billed_quantity: billed_hours,
        protection: Protection::None,
    }
}

pub(super) fn pipeline_evidence(executions: i128, idle_days: i128) -> OtherEvidence {
    OtherEvidence {
        resource_kind: ResourceKind::CodepipelinePipeline,
        dependents: None,
        executions_in_lookback: Some(executions),
        last_activity_days_ago: Some(idle_days),
        billed_quantity: 1,
        protection: Protection::None,
    }
}

pub(super) fn dms_input(subject: &str, evidence: OtherEvidence) -> AssessmentInput<'_> {
    AssessmentInput {
        subject,
        check: CheckId::UnusedDmsInstance,
        evidence,
        rate: rate_for(CheckId::UnusedDmsInstance),
    }
}

pub(super) fn pipeline_input(subject: &str, evidence: OtherEvidence) -> AssessmentInput<'_> {
    AssessmentInput {
        subject,
        check: CheckId::StaleCodepipeline,
        evidence,
        rate: rate_for(CheckId::StaleCodepipeline),
    }
}

/// Keep input-validation errors observable instead of silently substituting a classification.
pub(super) fn one(input: AssessmentInput<'_>) -> TestResult<Classification> {
    let (check, subject) = (input.check, input.subject);
    let report = evaluate(&[input])?;
    report
        .item_for(check, subject)
        .map(|item| item.classification())
        .ok_or_else(|| "item missing".into())
}

pub(super) fn assert_class(input: AssessmentInput<'_>, expected: Classification) -> TestResult {
    assert_eq!(one(input)?, expected);
    Ok(())
}

fn expected_dms_property_class(evidence: OtherEvidence) -> Classification {
    let scope = match evidence.dependents {
        Some(scope) => scope,
        None => return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
    };
    if scope < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if scope != 0 {
        return Classification::NotEligible;
    }
    let days = match evidence.last_activity_days_ago {
        Some(days) => days,
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
    };
    if days < 0 || evidence.billed_quantity < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if days <= 30 {
        return Classification::NotEligible;
    }
    let Some(cost) = evidence.billed_quantity.checked_mul(DMS_RATE) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    if cost > 0 && cost >= THRESHOLD {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

fn expected_pipeline_property_class(evidence: OtherEvidence) -> Classification {
    match evidence.executions_in_lookback {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(executions) if executions < 0 => {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        Some(0) => {}
        Some(_) => return Classification::NotEligible,
    }
    let days = match evidence.last_activity_days_ago {
        Some(days) => days,
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
    };
    if days < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if days <= 90 {
        Classification::NotEligible
    } else {
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    }
}
/// The stale/unpriced outcome is reachable only through the P signal: zero
/// executions across the whole lookback and inactivity strictly past 90 days.
/// Both boundary directions are pinned here, and the unpriced result never
/// carries a savings claim.
#[test]
fn stale_pipeline_boundary_reaches_unpriced_assessment() -> TestResult {
    let stale_subject = "stale-past-lookback";
    assert_class(
        pipeline_input(stale_subject, pipeline_evidence(0, 91)),
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )?;
    let stale = one(pipeline_input(stale_subject, pipeline_evidence(0, 91)))?;
    assert!(
        !stale.is_priced(),
        "unpriced stale pipeline claimed savings"
    );
    assert_eq!(stale.monthly_savings(), 0);

    // Boundary direction one: inactivity exactly at the lookback edge is still
    // active, so the signal does not qualify.
    assert_class(
        pipeline_input("active-at-lookback", pipeline_evidence(0, 90)),
        Classification::NotEligible,
    )?;
    // Boundary direction two: any execution inside the lookback excludes the
    // subject regardless of inactivity.
    assert_class(
        pipeline_input("active-one-execution", pipeline_evidence(1, 91)),
        Classification::NotEligible,
    )?;
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x05_2026),
        .. ProptestConfig::default()
    })]

    #[test]
    fn prop_duplicate_inputs_preserve_check_evidence_and_oracle_classification(
        dms_dependents in proptest::option::of(-1i128..=2),
        dms_days in proptest::option::of(-1i128..=120),
        dms_hours in -1i128..=1_000,
        pipeline_executions in proptest::option::of(-1i128..=2),
        pipeline_days in proptest::option::of(-1i128..=180),
    ) {
        let mut dms = dms_evidence(0, 0, dms_hours);
        dms.dependents = dms_dependents;
        dms.last_activity_days_ago = dms_days;
        let mut pipeline = pipeline_evidence(0, 0);
        pipeline.executions_in_lookback = pipeline_executions;
        pipeline.last_activity_days_ago = pipeline_days;
        let cases = [
            (dms_input("property-dms", dms), expected_dms_property_class(dms)),
            (pipeline_input("property-pipeline", pipeline), expected_pipeline_property_class(pipeline)),
        ];
        for (input, oracle) in cases {
            let singleton = evaluate(&[input.clone()]).map_err(|error| TestCaseError::fail(format!("bounded policy fixture failed: {error}")))?;
            let duplicated = evaluate(&[input.clone(), input.clone()]).map_err(|error| TestCaseError::fail(format!("duplicate policy fixture failed: {error}")))?;
            prop_assert_eq!(singleton.items().len(), 1);
            prop_assert_eq!(duplicated.items().len(), 1);
            let singleton = singleton.items().first().ok_or_else(|| TestCaseError::fail("singleton item missing"))?;
            let duplicated = duplicated.items().first().ok_or_else(|| TestCaseError::fail("duplicate item missing"))?;
            prop_assert_eq!(singleton.check(), input.check);
            prop_assert_eq!(singleton.evidence(), input.evidence);
            prop_assert_eq!(singleton.classification(), oracle);
            prop_assert_eq!(duplicated.check(), input.check);
            prop_assert_eq!(duplicated.evidence(), input.evidence);
            prop_assert_eq!(duplicated.classification(), oracle);
        }
    }
}

#[path = "wother05_tests/consumer.rs"]
mod consumer;
#[path = "wother05_tests/insufficient.rs"]
mod insufficient;
#[path = "wother05_tests/near_miss.rs"]
mod near_miss;
#[path = "wother05_tests/positive.rs"]
mod positive;
