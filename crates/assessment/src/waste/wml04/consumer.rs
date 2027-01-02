use crate::waste::wec_wml_shared::{self, ProjectionInput, ProjectionPolicy};

use super::{CheckId, Classification, NotAssessedReason};

wec_wml_shared::ec2_projection_api!();

impl ProjectionPolicy for Policy {
    wec_wml_shared::ec2_projection_methods!();

    fn pre_classify(input: &ProjectionInput<'_, Self>) -> Result<(), SavingsProjectionError> {
        if input.evidence.deployed_resource_digest
            != Some(*input.finding.resource().digest().as_bytes())
        {
            return Err(SavingsProjectionError::NotPriced(
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
            ));
        }
        Ok(())
    }

    fn priced_monthly_savings(
        input: &ProjectionInput<'_, Self>,
        classification: Self::Classification,
    ) -> Result<i128, SavingsProjectionError> {
        if input.check == CheckId::IdleAsyncEndpoint {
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
        input: &ProjectionInput<'_, Self>,
    ) -> Result<Option<i128>, SavingsProjectionError> {
        match (
            input.evidence.peak_gpu_utilization_percent,
            input.evidence.min_gpu_utilization_percent,
            input.evidence.lookback_hours,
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
