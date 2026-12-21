//! Tests for the wother05 waste classification and its report consumer.

use super::{
    AssessmentInput, CheckId, Classification, MAX_ITEMS, MAX_SUBJECT_BYTES, NotAssessedReason,
    OtherError, OtherEvidence, OtherReport, Protection, ResourceKind, UnitRate, classify,
    definition, evaluate, priced, scope_reason, scope_value,
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub(super) const DMS_RATE: i128 = 100;
pub(super) const PIPELINE_RATE: i128 = 0;
pub(super) const THRESHOLD: i128 = 100;
pub(super) const DMS_SOURCE: &str = "AWS::DMS::ReplicationInstance";

pub(super) fn rate_for(check: CheckId) -> UnitRate {
    let per_unit = match check {
        CheckId::UnusedDmsInstance => Some(DMS_RATE),
        CheckId::StaleCodepipeline => None,
    };
    UnitRate::test_rate(check, per_unit)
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

#[path = "wother05_tests/consumer.rs"]
mod consumer;
#[path = "wother05_tests/insufficient.rs"]
mod insufficient;
#[path = "wother05_tests/near_miss.rs"]
mod near_miss;
#[path = "wother05_tests/positive.rs"]
mod positive;
