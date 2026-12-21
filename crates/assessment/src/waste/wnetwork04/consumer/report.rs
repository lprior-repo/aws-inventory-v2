#![cfg(not(inventory_verus))]

use super::{Assessment, BatchError, CoreDecision, MAX_BATCH_EVIDENCE, NetworkEvidence, evaluate};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_RECOMMENDATIONS, SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use std::vec::Vec;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReportProjectionError {
    #[error("network report batch exceeds the consumer limit")]
    TooManyRows,
    #[error("network evidence batch contains conflicting subject evidence")]
    ConflictingEvidence,
    #[error("network assessment has no unique matching current report finding")]
    UnboundFinding,
    #[error("network assessment has no verified positive priced component: {0:?}")]
    NotPriced(CoreDecision),
    #[error("duplicate network assessment binding")]
    DuplicateBinding,
    #[error("network savings amount cannot be represented exactly in report currency")]
    AmountNotRepresentable,
    #[error("report recommendation allocation failed")]
    AllocationFailed,
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
}

struct BoundReportRow<'view> {
    check_id: super::CheckId,
    finding: FindingView<'view>,
    amount: String,
}

fn current_finding_ordinal(view: &AssessmentView<'_>, requested: FindingView<'_>) -> Option<u32> {
    let ordinal = view.findings().position(|candidate| {
        candidate.stable_id() == requested.stable_id()
            && candidate.finding() == requested.finding()
            && candidate.resource() == requested.resource()
            && candidate.rank() == requested.rank()
    })?;
    u32::try_from(ordinal).ok()
}

fn matching_finding<'view>(
    view: &AssessmentView<'view>,
    assessment: &Assessment<'_>,
) -> Option<(u32, FindingView<'view>)> {
    let subject = assessment.subject()?;
    let provenance = assessment.provenance()?;
    let Some(expected_period) = assessment
        .interval()
        .and_then(|interval| u64::try_from(interval.start_ms).ok())
    else {
        return None;
    };
    let mut found = None;
    for finding in view.findings() {
        if finding.finding().rule_id() != assessment.check_id().finding_rule_id()
            || finding
                .finding()
                .selected_provenance()
                .evidence_reference()
                .as_bytes()
                != provenance
            || finding.finding().period() != expected_period
            || finding.resource().id.as_str() != subject.resource_id
            || finding.resource().account.as_str() != subject.account
            || finding.resource().region.as_str() != subject.region
            || finding.resource().kind.as_str() != subject.kind.aws_kind()
        {
            continue;
        }
        let ordinal = current_finding_ordinal(view, finding)?;
        if found.replace((ordinal, finding)).is_some() {
            return None;
        }
    }
    found
}

fn amount_text(amount: i128) -> Result<String, ReportProjectionError> {
    if amount <= 0 {
        return Err(ReportProjectionError::AmountNotRepresentable);
    }
    const SCALE: i128 = 10_i128.pow(crate::prices::p01::MONEY_SCALE);
    let whole = amount / SCALE;
    let fraction =
        u64::try_from(amount % SCALE).map_err(|_| ReportProjectionError::AmountNotRepresentable)?;
    let mut digits = 1usize;
    let mut rest = whole / 10;
    while rest > 0 {
        digits = digits
            .checked_add(1)
            .ok_or(ReportProjectionError::AmountNotRepresentable)?;
        rest /= 10;
    }
    let scale_digits = usize::try_from(crate::prices::p01::MONEY_SCALE)
        .map_err(|_| ReportProjectionError::AmountNotRepresentable)?;
    let capacity = digits
        .checked_add(scale_digits)
        .and_then(|length| length.checked_add(1))
        .filter(|length| *length <= crate::report::csv::savings::MAX_SAVINGS_AMOUNT_BYTES)
        .ok_or(ReportProjectionError::AmountNotRepresentable)?;
    let mut text = String::new();
    text.try_reserve_exact(capacity)
        .map_err(|_| ReportProjectionError::AllocationFailed)?;
    use std::fmt::Write;
    write!(text, "{whole}.{fraction:0scale_digits$}")
        .map_err(|_| ReportProjectionError::AmountNotRepresentable)?;
    Ok(text)
}

/// Run the public network assessment batch consumer, then project its complete
/// result through the live share-safe report. No successful prefix escapes when
/// a later assessment or report binding is rejected.
pub fn evaluate_savings_batch<'data>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'_>,
    evidence: &[NetworkEvidence<'data>],
) -> Result<String, ReportProjectionError> {
    if evidence.len() > MAX_BATCH_EVIDENCE {
        return Err(ReportProjectionError::TooManyRows);
    }
    let assessments = evaluate(evidence).map_err(|error| match error {
        BatchError::TooManyEvidence => ReportProjectionError::TooManyRows,
        BatchError::ConflictingEvidence { .. } => ReportProjectionError::ConflictingEvidence,
        BatchError::AllocationFailed => ReportProjectionError::AllocationFailed,
    })?;
    project_savings_batch(view, safe_report, &assessments)
}

fn project_savings_batch(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    assessments: &[Assessment<'_>],
) -> Result<String, ReportProjectionError> {
    if assessments.len() > MAX_BATCH_EVIDENCE || assessments.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(ReportProjectionError::TooManyRows);
    }
    let mut rows = Vec::new();
    rows.try_reserve_exact(assessments.len())
        .map_err(|_| ReportProjectionError::AllocationFailed)?;
    let mut assessments_seen = Vec::new();
    assessments_seen
        .try_reserve_exact(assessments.len())
        .map_err(|_| ReportProjectionError::AllocationFailed)?;
    for assessment in assessments {
        let (ordinal, finding) =
            matching_finding(view, assessment).ok_or(ReportProjectionError::UnboundFinding)?;
        if !safe_report.finding_matches(
            ordinal,
            finding.finding(),
            finding.resource(),
            finding.rank(),
        ) {
            return Err(ReportProjectionError::UnboundFinding);
        }
        if rows.iter().any(|prior: &BoundReportRow<'_>| {
            prior.check_id == assessment.check_id()
                && prior.finding.resource().digest() == finding.resource().digest()
        }) {
            return Err(ReportProjectionError::DuplicateBinding);
        }
        let CoreDecision::Priced { amount } = assessment.decision() else {
            return Err(ReportProjectionError::NotPriced(assessment.decision()));
        };
        if assessment.savings() != Some(amount)
            || !assessment.component().is_some_and(|component| {
                component.check_id() == assessment.check_id() && component.amount() == amount
            })
        {
            return Err(ReportProjectionError::NotPriced(assessment.decision()));
        }
        assessments_seen.push((assessment.check_id(), assessment.subject()));
        rows.push(BoundReportRow {
            check_id: assessment.check_id(),
            finding,
            amount: amount_text(amount)?,
        });
    }
    for finding in view.findings() {
        let ordinal =
            current_finding_ordinal(view, finding).ok_or(ReportProjectionError::UnboundFinding)?;
        if !safe_report.finding_matches(
            ordinal,
            finding.finding(),
            finding.resource(),
            finding.rank(),
        ) {
            return Err(ReportProjectionError::UnboundFinding);
        }
        if assessments_seen.iter().any(|(check, subject)| {
            let Some(subject) = subject else {
                return true;
            };
            finding.finding().rule_id() == check.finding_rule_id()
                && finding.resource().id.as_str() == subject.resource_id
                && finding.resource().account.as_str() == subject.account
                && finding.resource().region.as_str() == subject.region
                && finding.resource().kind.as_str() == subject.kind.aws_kind()
        }) && !rows.iter().any(|row: &BoundReportRow<'_>| {
            row.finding.finding() == finding.finding()
                && row.finding.resource() == finding.resource()
        }) {
            return Err(ReportProjectionError::UnboundFinding);
        }
    }

    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(rows.len())
        .map_err(|_| ReportProjectionError::AllocationFailed)?;
    for row in &rows {
        let period = match row.check_id {
            super::CheckId::FirewallEndpoint => BillingPeriod::Daily,
            super::CheckId::Accelerator => BillingPeriod::Weekly,
        };
        recommendations.push(SavingsRecommendationInput::new(
            row.finding,
            Some(row.amount.as_str()),
            "USD",
            period,
        )?);
    }
    Ok(encode_savings_csv(view, safe_report, &recommendations)?)
}
