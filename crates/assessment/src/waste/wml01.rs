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
//! The pure classifier accepts arithmetic evidence and an unbound quote only;
//! it cannot authenticate AWS observations. The projection consumer validates
//! findings and classifier outcomes, but refuses every priced scalar claim
//! until authoritative deployment, meter, and region/date/instance pricing
//! evidence is available.

mod decision;
pub mod policy;

pub use decision::{
    CheckId, Classification, DependencyScope, ELIGIBLE_KIND, EndpointEvidence,
    MAX_OVERSIZED_INVOCATIONS_PER_MINUTE, MIN_LOOKBACK_MINUTES, MIN_OVERSIZED_SAVINGS_MICROS,
    NotAssessedReason, RateQuote, SignalSource, classify, threshold_classification,
};

#[cfg(test)]
mod tests;

pub mod consumer;
