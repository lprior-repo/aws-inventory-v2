//! wdynamodb01 — idle provisioned DynamoDB tables and unused secondary indexes.
//!
//! The deterministic classifier is shared unchanged by native consumers and
//! the Verus proof. Consumer code joins each result to its exact current-view
//! finding and then to the existing savings projection boundary.

mod decision;

pub use decision::{
    BillingMode, CheckId, Classification, DynamoDbEvidence, DynamoDbPolicy, DynamoDbRates,
    NotAssessedReason, ResourceKind, classify, threshold_classification,
};

#[cfg(not(inventory_verus))]
mod consumer;

#[cfg(not(inventory_verus))]
pub use consumer::{
    assess_dynamodb, classify_batch, current_recommendations, evidence_reference,
    priced_amount_text, recommendations, savings_input, DynamoDbAssessment, DynamoDbBinding,
    DynamoDbInput, DynamoDbRequest, DynamoDbResult, SavingsOutcome, SavingsRecommendation,
};

#[cfg(test)]
mod tests {
    include!("wdynamodb01/tests.rs");
}
