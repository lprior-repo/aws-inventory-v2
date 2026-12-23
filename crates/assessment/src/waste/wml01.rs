mod decision;
pub mod policy;

pub use decision::{
    CheckId, Classification, ELIGIBLE_KIND, EndpointEvidence, HOURS_PER_DAY, NotAssessedReason,
    OBSERVATION_DAYS, QuoteBinding, QuoteSource, RateQuote, SignalSource, classify,
    required_minimum_replicas,
};

#[cfg(test)]
mod tests;

pub mod consumer;
