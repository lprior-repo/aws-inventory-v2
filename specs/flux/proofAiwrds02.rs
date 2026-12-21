//! Flux refinement types for wrds02: the threshold decision core is shared
//! between the production classifier and this proof, so the refinement
//! obligations stay linked to the same executable code the consumer runs.

#[path = "../../crates/assessment/src/waste/wrds02/decision.rs"]
pub mod decision;

#[cfg(flux)]
mod flux_contracts {
    use super::decision::{MonthlyRate, RdsEvidence};

    /// A resolved run-rate: present and non-negative.
    #[flux::refinetype]
    pub type ResolvedRate[i128] where
        inner.usd_micros_per_month.is_some()
            && 0 <= inner.usd_micros_per_month.unwrap_or(0);

    /// A valid deployed resource: present observations, a positive interval,
    /// identity and no protection, all proven before a savings row may publish.
    #[flux::refinetype]
    pub type DeployedResource
    where
        inner.connections_in_window.is_some()
            && inner.lookback_hours.is_some()
            && inner.lookback_hours.unwrap_or(0) > 0
            && inner.deployed_resource_digest.is_some()
            && inner.protection.is_none(),
    ;

    /// A valid threshold: the model's fixed review floor.
    #[flux::refinetype]
    pub type Threshold[i128] where inner > 0;

    /// Contract: a priced classification requires proven quantities plus a
    /// resolved non-negative run-rate, and publishes the resolved rate.
    #[flux::sig(
        fn (
            check: decision::CheckId,
            evidence: &RdsEvidence,
            rate: &MonthlyRate,
            ceiling: i128,
            threshold: i128,
        ) -> decision::Classification
        requires
            evidence.deployed_resource_digest.is_some()
                && evidence.connections_in_window.is_some()
                && evidence.lookback_hours.is_some()
                && evidence.protection.is_none()
                && rate.usd_micros_per_month.is_some()
                && rate.usd_micros_per_month.unwrap_or(0) >= 0,
        ensures
            match ret {
                decision::Classification::Priced { monthly_savings } => {
                    monthly_savings == rate.usd_micros_per_month.unwrap_or(0)
                }
                _ => true,
            },
    )]
    pub fn classify_contract(
        check: decision::CheckId,
        evidence: &RdsEvidence,
        rate: &MonthlyRate,
        ceiling: i128,
        threshold: i128,
    ) -> decision::Classification {
        decision::classify(check, *evidence, *rate, ceiling, threshold)
    }

    /// Contract: the threshold decision is exclusive — priced iff positive and
    /// at or above the threshold, otherwise below-threshold carrying the delta.
    #[flux::sig(
        fn (savings: i128, threshold: i128) -> decision::Classification
        ensures
            match ret {
                decision::Classification::Priced { monthly_savings } => {
                    monthly_savings == savings && savings > 0 && savings >= threshold
                }
                decision::Classification::BelowThreshold { delta } => {
                    delta == savings && (savings <= 0 || savings < threshold)
                }
                _ => false,
            },
    )]
    pub fn threshold_contract(savings: i128, threshold: i128) -> decision::Classification {
        decision::threshold_classification(savings, threshold)
    }
}
