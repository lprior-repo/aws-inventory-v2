//! Idle load-balancer hygiene with explicit evidence and pricing boundaries.
//!
//! A hygiene match is never itself a billing claim. Prices are joined only
//! when the period-bearing subject, check, interval, units, source, provenance,
//! quantity, current view/log finding, exact evidence and resource all agree.
//! Missing, replaced or ambiguous evidence is unknown, never a credible zero.

mod core;
#[cfg(not(inventory_verus))]
mod identity;
#[cfg(not(inventory_verus))]
mod pricing;
#[cfg(not(inventory_verus))]
mod report;
mod threshold;

pub use core::{
    classify, Assessment, AwsSource, CheckId, Classification, Decision, EvidenceScope, Exclusion,
    Interval, Kind, NotAssessedReason, Observation, PolicyCore, Price, PriceSource, PriceUnit,
    Pricing, Provenance, Protection, Remediation, Signal, SignalUnit, UnpricedReason, LOOKBACK_MS,
    MONEY_SCALE,
};
#[cfg(not(inventory_verus))]
pub use core::{
    assess_batch, Batch, BatchError, Item, Policy, MAX_OBSERVATIONS, MAX_PRICES, POLICIES,
};
#[cfg(not(inventory_verus))]
pub use identity::IdentityError;
#[cfg(not(inventory_verus))]
pub use pricing::{ScopedPrice, PricingAdapterError, proven_price};
#[cfg(not(inventory_verus))]
pub use report::{SavingsReportError, encode_scoped_savings};
#[cfg(inventory_verus)]
pub use core::{
    classify_spec, decision_spec, eligible_spec, matched_spec, observation_fault_spec,
    policy_core_spec, price_fault_spec,
};

#[cfg(test)]
mod tests;
