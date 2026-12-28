use super::hourly;
#[cfg(inventory_verus)]
use super::micros;
mod decision;

#[cfg(not(inventory_verus))]
use super::wec_wml_shared::RateBinding;
pub use decision::{
    CheckId, Classification, NotAssessedReason, OnDemandRate, POLICY_TABLE, PolicyDescriptor,
    WorkloadEvidence, WorkloadKind, classify, threshold_classification,
};

#[cfg(not(inventory_verus))]
crate::waste::wec_wml_shared::impl_ec2_rate_binding!();

#[cfg(test)]
mod tests;

pub mod consumer;

#[cfg(test)]
mod consumer_tests;
