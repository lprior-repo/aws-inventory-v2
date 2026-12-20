//! Current-only projection into the existing savings CSV consumer. Findings,
//! identities, provenance and periods are supplied by the live report; this
//! module does not synthesize report or AWS evidence.
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_CSV_OUTPUT_BYTES, MAX_SAVINGS_RECOMMENDATIONS, SAVINGS_CSV_HEADER,
    SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;

use super::{CheckId, Classification};

const MAX_AMOUNT_TEXT_BYTES: usize = crate::report::csv::savings::MAX_SAVINGS_AMOUNT_BYTES;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SavingsProjectionError {
    #[error("classification cannot be projected as savings: {0:?}")]
    NotPriced(Classification),
    #[error("savings amount cannot be represented")]
    AmountNotRepresentable,
    #[error("finding is not bound to the current assessment")]
    NotCurrentFinding,
    #[error("finding rule does not match the selected waste check")]
    FindingRuleMismatch,
    #[error("duplicate savings binding in batch")]
    DuplicateBinding,
    #[error("batch contains a row without a priced savings result")]
    BatchRowNotPriced,
    #[error("batch exceeds the savings recommendation limit")]
    TooManyRows,
    #[error("batch exceeds the savings CSV output limit")]
    OutputTooLarge,
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
}

fn amount_text(monthly_savings: i128) -> Result<String, SavingsProjectionError> {
    if monthly_savings <= 0 {
        return Err(SavingsProjectionError::AmountNotRepresentable);
    }
    let whole = monthly_savings / 1_000_000;
    let fraction = u64::try_from(monthly_savings % 1_000_000)
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    let mut digits = 1usize;
    let mut rest = whole / 10;
    while rest > 0 {
        digits = digits
            .checked_add(1)
            .ok_or(SavingsProjectionError::AmountNotRepresentable)?;
        rest /= 10;
    }
    let capacity = digits
        .checked_add(7)
        .filter(|size| *size <= MAX_AMOUNT_TEXT_BYTES)
        .ok_or(SavingsProjectionError::AmountNotRepresentable)?;
    let mut text = String::new();
    text.try_reserve_exact(capacity)
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    use std::fmt::Write;
    write!(text, "{whole}.{fraction:06}")
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    Ok(text)
}

fn current_finding_ordinal(view: &AssessmentView<'_>, requested: FindingView<'_>) -> Option<u32> {
    let ordinal = view.findings().position(|candidate| {
        candidate.stable_id() == requested.stable_id()
            && candidate.finding() == requested.finding()
            && candidate.resource() == requested.resource()
            && candidate.rank() == requested.rank()
            && candidate.finding().period() == requested.finding().period()
            && candidate
                .finding()
                .selected_provenance()
                .evidence_reference()
                == requested
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
    })?;
    u32::try_from(ordinal).ok()
}

fn identity(check: CheckId, finding: FindingView<'_>) -> (CheckId, [u8; 32]) {
    (check, *finding.resource().digest().as_bytes())
}

fn project_one(
    check: CheckId,
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: super::WorkloadEvidence,
    rate: super::OnDemandRate,
    threshold: i128,
) -> Result<String, SavingsProjectionError> {
    let Some(report_local_id) = current_finding_ordinal(view, finding) else {
        return Err(SavingsProjectionError::NotCurrentFinding);
    };
    if finding.finding().rule_id() != check.finding_rule_id() {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
    if evidence.deployed_resource_digest != Some(*finding.resource().digest().as_bytes()) {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(super::NotAssessedReason::MissingDeployedIdentity),
        ));
    }
    let classification = super::classify(check, evidence, rate, threshold);
    if check == CheckId::IdleAsyncEndpoint {
        return match classification {
            Classification::NotAssessed(_) | Classification::NotEligible => {
                Err(SavingsProjectionError::NotPriced(classification))
            }
            Classification::Priced { .. } | Classification::BelowThreshold { .. } => {
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(super::NotAssessedReason::MissingRateBinding),
                ))
            }
        };
    }
    let Classification::Priced { monthly_savings } = classification else {
        return Err(SavingsProjectionError::NotPriced(classification));
    };
    let required_quantity_hours = match (
        evidence.peak_gpu_utilization_percent,
        evidence.min_gpu_utilization_percent,
        evidence.lookback_hours,
    ) {
        (Some(peak), Some(min), Some(lookback)) if min <= peak && peak >= 0 && min >= 0 => {
            let Some(headroom) = peak.checked_sub(min) else {
                return Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(super::NotAssessedReason::ArithmeticOverflow),
                ));
            };
            if lookback == 0 {
                Some(0)
            } else {
                let Some(hours) = headroom
                    .checked_mul(lookback)
                    .and_then(|scaled| scaled.checked_div(100))
                else {
                    return Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(super::NotAssessedReason::ArithmeticOverflow),
                    ));
                };
                Some(hours)
            }
        }
        _ => None,
    };
    if !rate.is_bound_to(
        check,
        finding,
        required_quantity_hours,
        evidence.instance_type_digest,
    ) {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(super::NotAssessedReason::MissingRateBinding),
        ));
    }
    if finding.resource().kind.as_str() != "AWS::EC2::Instance"
        || !safe_report.finding_matches(
            report_local_id,
            finding.finding(),
            finding.resource(),
            finding.rank(),
        )
    {
        return Err(SavingsProjectionError::NotCurrentFinding);
    }
    let text = amount_text(monthly_savings)?;
    let recommendation = SavingsRecommendationInput::new(
        finding,
        Some(text.as_str()),
        "USD",
        BillingPeriod::Monthly,
    )
    .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    encode_savings_csv(view, safe_report, &[recommendation])
        .map_err(SavingsProjectionError::Projection)
}

/// Project a batch from the same live report. Only exact current finding
/// bindings are eligible; duplicate (check, deployed resource) bindings fail
/// closed, while distinct check IDs remain isolated.
pub fn project_savings_batch(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[(
        CheckId,
        FindingView<'_>,
        super::WorkloadEvidence,
        super::OnDemandRate,
        i128,
    )],
) -> Result<String, SavingsProjectionError> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRows);
    }
    let mut seen: Vec<(CheckId, [u8; 32])> = Vec::new();
    seen.try_reserve_exact(rows.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    let mut csv = String::new();
    csv.try_reserve_exact(SAVINGS_CSV_HEADER.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    csv.push_str(SAVINGS_CSV_HEADER);
    for (check, finding, evidence, rate, threshold) in rows {
        if current_finding_ordinal(view, *finding).is_none() {
            return Err(SavingsProjectionError::NotCurrentFinding);
        }
        let binding = identity(*check, *finding);
        if seen.contains(&binding) {
            return Err(SavingsProjectionError::DuplicateBinding);
        }
        seen.try_reserve(1)
            .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
        let document = project_one(
            *check,
            view,
            safe_report,
            *finding,
            *evidence,
            *rate,
            *threshold,
        )
        .map_err(|_| SavingsProjectionError::BatchRowNotPriced)?;
        let body = document
            .strip_prefix(SAVINGS_CSV_HEADER)
            .ok_or(SavingsProjectionError::NotCurrentFinding)?;
        let next_len = csv
            .len()
            .checked_add(body.len())
            .filter(|length| *length <= MAX_SAVINGS_CSV_OUTPUT_BYTES)
            .ok_or(SavingsProjectionError::OutputTooLarge)?;
        let additional = next_len
            .checked_sub(csv.len())
            .ok_or(SavingsProjectionError::OutputTooLarge)?;
        csv.try_reserve(additional)
            .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
        csv.push_str(body);
        seen.push(binding);
    }
    Ok(csv)
}

/// Current-only single-row projection. The check ID is an explicit binding
/// input so callers cannot accidentally reuse a finding for another policy.
pub fn project_savings_row(
    check: CheckId,
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: super::WorkloadEvidence,
    rate: super::OnDemandRate,
    threshold: i128,
) -> Result<String, SavingsProjectionError> {
    project_one(check, view, safe_report, finding, evidence, rate, threshold)
}
