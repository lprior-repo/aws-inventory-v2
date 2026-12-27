//! wec207 — EC2 off-hours non-production runtime and unmatched reservation
//! coverage. The pure decision core lives in `wec207/decision.rs` and is used
//! unchanged by the native consumer and the Verus root proof.

mod decision;

#[cfg(not(inventory_verus))]
use decision::RateBinding;
pub use decision::{
    CheckId, Classification, NotAssessedReason, OnDemandRate, WorkloadClass, WorkloadEvidence,
    classify, threshold_classification,
};

#[cfg(not(inventory_verus))]
crate::waste::wec_wml_shared::impl_ec2_rate_binding!();

#[cfg(test)]
mod tests;

pub mod consumer;

#[cfg(test)]
mod consumer_tests {
    use super::consumer::consumer_tests;

    #[test]
    fn live_report_projection_and_evidence_recovery() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::live_report_projection_and_evidence_recovery()?;
        Ok(())
    }

    #[test]
    fn unpriced_and_stale_findings_are_rejected() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::unpriced_and_stale_findings_are_rejected()?;
        Ok(())
    }

    #[test]
    fn foreign_finding_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::foreign_finding_is_rejected()?;
        Ok(())
    }

    #[test]
    fn redaction_and_cost_consent_are_retained() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::redaction_and_cost_consent_are_retained()?;
        Ok(())
    }

    #[test]
    fn duplicate_binding_fails_but_distinct_check_projects()
    -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::duplicate_binding_fails_but_distinct_check_projects()?;
        Ok(())
    }
}
