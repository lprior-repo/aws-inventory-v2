//! wml04 — ML GPU inference headroom and idle async endpoint hygiene.
//! The pure decision core lives in `wml04/decision.rs` and is used unchanged
//! by the native consumer and the Verus root proof. No billing claim is made
//! from a hygiene flag alone: pricing joins only on a proven rate binding for
//! the deployed finding and its evidenced quantity.

mod decision;

#[cfg(not(inventory_verus))]
use decision::RateBinding;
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
