use crate::evidence::view::FindingView;
use crate::waste::wec_wml_shared::{self, ProjectionPolicy};

use super::{CheckId, Classification, NotAssessedReason};

wec_wml_shared::ec2_projection_api!();

impl ProjectionPolicy for Policy {
    wec_wml_shared::ec2_projection_methods!();

    fn pre_classify(
        _check: Self::Check,
        finding: FindingView<'_>,
        evidence: Self::Evidence,
    ) -> Result<(), SavingsProjectionError> {
        if evidence.deployed_resource_digest != Some(*finding.resource().digest().as_bytes()) {
            return Err(SavingsProjectionError::NotPriced(
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
            ));
        }
        Ok(())
    }

    fn priced_monthly_savings(
        check: Self::Check,
        classification: Self::Classification,
        _finding: FindingView<'_>,
        _evidence: Self::Evidence,
    ) -> Result<i128, SavingsProjectionError> {
        if check == CheckId::IdleAsyncEndpoint {
            return Err(SavingsProjectionError::NotPriced(match classification {
                Classification::NotAssessed(_) | Classification::NotEligible => classification,
                Classification::Priced { .. } | Classification::BelowThreshold { .. } => {
                    Classification::NotAssessed(NotAssessedReason::MissingRateBinding)
                }
            }));
        }
        let Classification::Priced { monthly_savings } = classification else {
            return Err(SavingsProjectionError::NotPriced(classification));
        };
        Ok(monthly_savings)
    }

    fn required_quantity_hours(
        _check: Self::Check,
        evidence: Self::Evidence,
    ) -> Result<Option<i128>, SavingsProjectionError> {
        match (
            evidence.peak_gpu_utilization_percent,
            evidence.min_gpu_utilization_percent,
            evidence.lookback_hours,
        ) {
            (Some(peak), Some(min), Some(lookback)) if min <= peak && peak >= 0 && min >= 0 => {
                super::decision::checked_idle_hours(peak, min, lookback)
                    .map(Some)
                    .ok_or(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    ))
            }
            _ => Ok(None),
        }
    }
}
