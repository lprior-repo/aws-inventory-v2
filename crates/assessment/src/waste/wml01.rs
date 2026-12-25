mod decision;
pub mod policy;
pub mod quote;

pub use decision::{
    CheckId, Classification, ELIGIBLE_KIND, EndpointEvidence, HOURS_PER_DAY, NotAssessedReason,
    OBSERVATION_DAYS, QuoteBinding, RateQuote, SignalSource, classify, required_minimum_replicas,
};
pub use quote::{PairedQuoteError, instance_type_digest, price_paired_quote};

#[cfg(test)]
mod tests;

pub mod consumer;
