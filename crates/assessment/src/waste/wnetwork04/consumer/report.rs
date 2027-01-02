#![cfg(not(inventory_verus))]

use super::{Assessment, BatchError, CoreDecision, MAX_BATCH_EVIDENCE, NetworkEvidence, evaluate};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_RECOMMENDATIONS, SavingsInputError, SavingsRecommendationInput,
    encode_savings_csv,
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
    #[error("network savings recommendation input is invalid: {0:?}")]
    InvalidSavingsInput(SavingsInputError),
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
type SeenAssessment<'a> = (super::CheckId, Option<super::Subject<'a>>);

fn matching_finding<'view>(
    view: &AssessmentView<'view>,
    assessment: &Assessment<'_>,
) -> Option<(u32, FindingView<'view>)> {
    let subject = assessment.subject()?;
    let provenance = assessment.provenance()?;
    let expected_period = u64::try_from(assessment.interval()?.start_ms).ok()?;
    let mut found = None;
    for (ordinal, finding) in view.findings().enumerate() {
        if finding.finding().rule_id() != assessment.check_id().finding_rule_id()
            || finding
                .finding()
                .selected_provenance()
                .evidence_reference()
                .as_bytes()
                != &provenance
            || finding.finding().period() != expected_period
            || finding.resource().id.as_str() != subject.resource_id
            || finding.resource().account.as_str() != subject.account
            || finding.resource().region.as_str() != subject.region
            || finding.resource().kind.as_str() != subject.kind.aws_kind()
        {
            continue;
        }
        let converted_ordinal = u32::try_from(ordinal).ok()?;
        if found.replace((converted_ordinal, finding)).is_some() {
            return None;
        }
    }
    found
}

fn monthly_amount_text(
    component: &super::PricedComponent<'_>,
) -> Result<String, ReportProjectionError> {
    crate::waste::priced_consumer::monthly_amount(component.amount(), component.quantity_scaled())
        .and_then(crate::waste::priced_consumer::scaled_amount_text)
        .map_err(|error| match error {
            crate::waste::priced_consumer::AmountError::Invalid => {
                ReportProjectionError::AmountNotRepresentable
            }
            crate::waste::priced_consumer::AmountError::Allocation => {
                ReportProjectionError::AllocationFailed
            }
        })
}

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

fn bound_assessment_row<'view, 'data>(
    view: &AssessmentView<'view>,
    safe_report: &ShareSafeReport<'_>,
    assessment: &Assessment<'data>,
    rows: &[BoundReportRow<'view>],
) -> Result<(BoundReportRow<'view>, SeenAssessment<'data>), ReportProjectionError> {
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
    let component = matching_priced_component(assessment, amount)
        .ok_or(ReportProjectionError::NotPriced(assessment.decision()))?;
    Ok((
        BoundReportRow {
            check_id: assessment.check_id(),
            finding,
            amount: monthly_amount_text(&component)?,
        },
        (assessment.check_id(), assessment.subject()),
    ))
}

fn bind_report_rows<'view, 'data>(
    view: &AssessmentView<'view>,
    safe_report: &ShareSafeReport<'_>,
    assessments: &[Assessment<'data>],
) -> Result<(Vec<BoundReportRow<'view>>, Vec<SeenAssessment<'data>>), ReportProjectionError> {
    let mut rows = Vec::new();
    rows.try_reserve_exact(assessments.len())
        .map_err(|_| ReportProjectionError::AllocationFailed)?;
    let mut assessments_seen = Vec::new();
    assessments_seen
        .try_reserve_exact(assessments.len())
        .map_err(|_| ReportProjectionError::AllocationFailed)?;
    for assessment in assessments {
        let (row, seen) = bound_assessment_row(view, safe_report, assessment, &rows)?;
        assessments_seen.push(seen);
        rows.push(row);
    }
    Ok((rows, assessments_seen))
}

fn finding_belongs_to_assessment(
    finding: &FindingView<'_>,
    check: super::CheckId,
    subject: &Option<super::Subject<'_>>,
) -> bool {
    let Some(present_subject) = subject else {
        return true;
    };
    finding.finding().rule_id() == check.finding_rule_id()
        && finding.resource().id.as_str() == present_subject.resource_id
        && finding.resource().account.as_str() == present_subject.account
        && finding.resource().region.as_str() == present_subject.region
        && finding.resource().kind.as_str() == present_subject.kind.aws_kind()
}

fn matching_priced_component<'data>(
    assessment: &Assessment<'data>,
    amount: i128,
) -> Option<super::PricedComponent<'data>> {
    if assessment.savings() != Some(amount) {
        return None;
    }
    assessment.component().filter(|component| {
        component.check_id() == assessment.check_id() && component.amount() == amount
    })
}

fn verify_view_findings(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[BoundReportRow<'_>],
    assessments_seen: &[SeenAssessment<'_>],
) -> Result<(), ReportProjectionError> {
    for (ordinal, finding) in view.findings().enumerate() {
        let converted_ordinal =
            u32::try_from(ordinal).map_err(|_| ReportProjectionError::UnboundFinding)?;
        if !safe_report.finding_matches(
            converted_ordinal,
            finding.finding(),
            finding.resource(),
            finding.rank(),
        ) {
            return Err(ReportProjectionError::UnboundFinding);
        }
        if assessments_seen
            .iter()
            .any(|(check, subject)| finding_belongs_to_assessment(&finding, *check, subject))
            && !rows.iter().any(|row: &BoundReportRow<'_>| {
                row.finding.finding() == finding.finding()
                    && row.finding.resource() == finding.resource()
            })
        {
            return Err(ReportProjectionError::UnboundFinding);
        }
    }
    Ok(())
}

fn encode_report_rows(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[BoundReportRow<'_>],
) -> Result<String, ReportProjectionError> {
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(rows.len())
        .map_err(|_| ReportProjectionError::AllocationFailed)?;
    for row in rows {
        recommendations.push(
            SavingsRecommendationInput::new(
                row.finding,
                Some(row.amount.as_str()),
                "USD",
                BillingPeriod::Monthly,
            )
            .map_err(ReportProjectionError::InvalidSavingsInput)?,
        );
    }
    Ok(encode_savings_csv(view, safe_report, &recommendations)?)
}

fn project_savings_batch(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    assessments: &[Assessment<'_>],
) -> Result<String, ReportProjectionError> {
    if assessments.len() > MAX_BATCH_EVIDENCE || assessments.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(ReportProjectionError::TooManyRows);
    }
    let (rows, assessments_seen) = bind_report_rows(view, safe_report, assessments)?;
    verify_view_findings(view, safe_report, &rows, &assessments_seen)?;
    encode_report_rows(view, safe_report, &rows)
}
