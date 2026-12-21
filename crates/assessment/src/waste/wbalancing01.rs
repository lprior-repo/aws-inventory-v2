//! Idle load-balancer hygiene with explicit evidence and pricing boundaries.
//!
//! A hygiene match is never itself a billing claim. Prices are joined only
//! when the period-bearing subject, check, interval, units, source, provenance,
//! quantity, current view/log finding, exact evidence and resource all agree.
//! Missing, replaced or ambiguous evidence is unknown, never a credible zero.

#[cfg(not(inventory_verus))]
mod consumer;
mod core;
#[cfg(not(inventory_verus))]
mod identity;
#[cfg(not(inventory_verus))]
mod pricing;
#[cfg(not(inventory_verus))]
mod producer;
#[cfg(not(inventory_verus))]
mod report;
mod threshold;

#[cfg(not(inventory_verus))]
pub use consumer::{
    BatchSavingsError, DeployedAssessmentError, DeployedPolicyInput, DeployedSavingsError,
    assess_deployed_batch, encode_batch_scoped_savings, encode_deployed_scoped_savings,
    encode_observation_scoped_savings,
};
pub use core::{
    Assessment, AwsSource, CheckId, Classification, Decision, EvidenceScope, Exclusion, Interval,
    Kind, LOOKBACK_MS, MONEY_SCALE, NotAssessedReason, Observation, PolicyCore, Price, PriceSource,
    PriceUnit, Pricing, Protection, Provenance, Remediation, Signal, SignalUnit, UnpricedReason,
    classify,
};
#[cfg(not(inventory_verus))]
pub use core::{
    Batch, BatchError, Item, MAX_OBSERVATIONS, MAX_PRICES, POLICIES, Policy, assess_batch,
};
#[cfg(inventory_verus)]
pub use core::{
    classify_spec, decision_spec, eligible_spec, matched_spec, observation_fault_spec,
    policy_core_spec, price_fault_spec,
};
#[cfg(not(inventory_verus))]
pub use identity::IdentityError;
#[cfg(not(inventory_verus))]
pub use pricing::{PricingAdapterError, ScopedPrice, proven_price};
#[cfg(not(inventory_verus))]
pub use report::{SavingsReportError, encode_scoped_savings};
#[cfg(not(inventory_verus))]
pub use producer::{
    DeployedBalancerEvidence, ListenerEvidence, MAX_DEPLOYED_RECORDS, ProducerError,
    TargetGroupEvidence, observation_from_deployed_evidence,
};

#[cfg(test)]
mod tests;
