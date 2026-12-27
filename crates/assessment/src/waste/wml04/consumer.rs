//! Current-only projection into the existing savings CSV consumer. Findings,
//! identities, provenance and periods are supplied by the live report; this
//! module does not synthesize report or AWS evidence.
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::redaction::ShareSafeReport;
use crate::waste::wec_wml_shared::{
    ProjectionPolicy, SavingsProjectionError as SharedSavingsProjectionError,
};

use super::{CheckId, Classification, NotAssessedReason};

pub type SavingsProjectionError = SharedSavingsProjectionError<Classification>;

struct Policy;

impl ProjectionPolicy for Policy {
    type Check = CheckId;
    type Classification = Classification;
    type Evidence = super::WorkloadEvidence;
    type Rate = super::OnDemandRate;

    fn finding_rule_id(check: Self::Check) -> &'static [u8] {
        check.finding_rule_id()
    }

    fn pre_classify(
        _check: Self::Check,
        finding: FindingView<'_>,
        evidence: Self::Evidence,
    ) -> Result<(), SharedSavingsProjectionError<Self::Classification>> {
        if evidence.deployed_resource_digest != Some(*finding.resource().digest().as_bytes()) {
            return Err(SharedSavingsProjectionError::NotPriced(
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
            ));
        }
        Ok(())
    }

    fn classify(
        check: Self::Check,
        evidence: Self::Evidence,
        rate: Self::Rate,
        threshold: i128,
    ) -> Self::Classification {
        super::classify(check, evidence, rate, threshold)
    }

    fn priced_monthly_savings(
        check: Self::Check,
        classification: Self::Classification,
        _finding: FindingView<'_>,
        _evidence: Self::Evidence,
    ) -> Result<i128, SharedSavingsProjectionError<Self::Classification>> {
        if check == CheckId::IdleAsyncEndpoint {
            return Err(SharedSavingsProjectionError::NotPriced(
                match classification {
                    Classification::NotAssessed(_) | Classification::NotEligible => classification,
                    Classification::Priced { .. } | Classification::BelowThreshold { .. } => {
                        Classification::NotAssessed(NotAssessedReason::MissingRateBinding)
                    }
                },
            ));
        }
        let Classification::Priced { monthly_savings } = classification else {
            return Err(SharedSavingsProjectionError::NotPriced(classification));
        };
        Ok(monthly_savings)
    }

    fn required_quantity_hours(
        _check: Self::Check,
        evidence: Self::Evidence,
    ) -> Result<Option<i128>, SharedSavingsProjectionError<Self::Classification>> {
        match (
            evidence.peak_gpu_utilization_percent,
            evidence.min_gpu_utilization_percent,
            evidence.lookback_hours,
        ) {
            (Some(peak), Some(min), Some(lookback)) if min <= peak && peak >= 0 && min >= 0 => {
                let Some(headroom) = peak.checked_sub(min) else {
                    return Err(SharedSavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    ));
                };
                if lookback == 0 {
                    return Ok(Some(0));
                }
                let Some(hours) = headroom
                    .checked_mul(lookback)
                    .and_then(|scaled| scaled.checked_div(100))
                else {
                    return Err(SharedSavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    ));
                };
                Ok(Some(hours))
            }
            _ => Ok(None),
        }
    }

    fn is_bound_to(
        rate: Self::Rate,
        check: Self::Check,
        finding: FindingView<'_>,
        required_quantity_hours: Option<i128>,
        instance_type_digest: Option<[u8; 32]>,
    ) -> bool {
        rate.is_bound_to(
            check,
            finding,
            required_quantity_hours,
            instance_type_digest,
        )
    }

    fn instance_type_digest(evidence: Self::Evidence) -> Option<[u8; 32]> {
        evidence.instance_type_digest
    }

    fn missing_rate_binding() -> Self::Classification {
        Classification::NotAssessed(NotAssessedReason::MissingRateBinding)
    }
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
    crate::waste::wec_wml_shared::project_savings_batch::<Policy>(view, safe_report, rows)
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
    crate::waste::wec_wml_shared::project_savings_row::<Policy>(
        check,
        view,
        safe_report,
        finding,
        evidence,
        rate,
        threshold,
    )
}
