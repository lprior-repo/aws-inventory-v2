//! wml01 — SageMaker endpoint waste policy slice with two stable check IDs.
//!
//! `wml01.idle_endpoint`: a deployed SageMaker endpoint whose endpoint-config
//! inventory observation carries zero invocations over the full lookback
//! window. `wml01.oversized_inference_min`: a deployed endpoint whose observed
//! invocations per minute fall at or below the oversized-inference threshold
//! while its deployed instance count exceeds the minimum. The pure decision
//! core below is the single production and proof artifact: the consumer and
//! the Verus root proof both call it unchanged.
//!
//! No billing claim ever comes from a hygiene flag alone: pricing joins only
//! on the proven instance-hours quantity through the bound on-demand rate,
//! and missing evidence yields `NotAssessed`, never zero or a negative claim.

mod decision;
pub mod policy;

pub use decision::{
    ELIGIBLE_KIND, MAX_OVERSIZED_INVOCATIONS_PER_MINUTE, MIN_LOOKBACK_MINUTES, MIN_OVERSIZED_SAVINGS_MICROS, CheckId, Classification, EndpointEvidence,
    NotAssessedReason, RateQuote, SignalSource, classify, threshold_classification,
};

#[cfg(test)]
mod tests;

pub mod consumer;
