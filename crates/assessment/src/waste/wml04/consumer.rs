//! Current-only projection into the existing savings CSV consumer. Findings,
//! identities, provenance and periods are supplied by the live report; this
//! module does not synthesize report or AWS evidence.
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS;
use crate::report::redaction::ShareSafeReport;
use crate::waste::priced_consumer::{
    EncodeError, amount_text, current_finding_ordinal, encode_monthly_usd,
};

use super::{CheckId, Classification};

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

impl From<EncodeError> for SavingsProjectionError {
    fn from(error: EncodeError) -> Self {
        match error {
            EncodeError::Amount => Self::AmountNotRepresentable,
            EncodeError::TooLarge => Self::OutputTooLarge,
            EncodeError::Projection(error) => Self::Projection(error),
        }
    }
}

fn priced_amount(
    check: CheckId,
    report_local_id: u32,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: super::WorkloadEvidence,
    rate: super::OnDemandRate,
    threshold: i128,
) -> Result<String, SavingsProjectionError> {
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
    amount_text(monthly_savings).ok_or(SavingsProjectionError::AmountNotRepresentable)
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
    let mut priced = Vec::new();
    priced
        .try_reserve_exact(rows.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    for &(check, finding, evidence, rate, threshold) in rows {
        let ordinal = current_finding_ordinal(view, finding)
            .ok_or(SavingsProjectionError::NotCurrentFinding)?;
        let binding = (check, *finding.resource().digest().as_bytes());
        if seen.contains(&binding) {
            return Err(SavingsProjectionError::DuplicateBinding);
        }
        let amount = priced_amount(
            check,
            ordinal,
            safe_report,
            finding,
            evidence,
            rate,
            threshold,
        )
        .map_err(|_| SavingsProjectionError::BatchRowNotPriced)?;
        priced.push((finding, Some(amount)));
        seen.push(binding);
    }
    encode_monthly_usd(view, safe_report, &priced).map_err(|error| match error {
        EncodeError::TooLarge => SavingsProjectionError::OutputTooLarge,
        EncodeError::Amount | EncodeError::Projection(_) => {
            SavingsProjectionError::BatchRowNotPriced
        }
    })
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
    let ordinal =
        current_finding_ordinal(view, finding).ok_or(SavingsProjectionError::NotCurrentFinding)?;
    let amount = priced_amount(
        check,
        ordinal,
        safe_report,
        finding,
        evidence,
        rate,
        threshold,
    )?;
    Ok(encode_monthly_usd(
        view,
        safe_report,
        &[(finding, Some(amount))],
    )?)
}
