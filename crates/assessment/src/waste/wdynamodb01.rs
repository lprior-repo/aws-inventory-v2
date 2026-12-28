use super::micros;
mod decision;

pub use decision::{
    BillingMode, CheckId, Classification, DynamoDbEvidence, DynamoDbPolicy, DynamoDbRates,
    NotAssessedReason, ResourceKind, classify, threshold_classification,
};

#[cfg(not(inventory_verus))]
mod consumer;

#[cfg(not(inventory_verus))]
pub use consumer::{
    DynamoDbAssessment, DynamoDbBinding, DynamoDbCapacityQuoteSelector, DynamoDbInput,
    DynamoDbQuoteSelector, DynamoDbRequest, DynamoDbResult, SavingsOutcome, SavingsRecommendation,
    assess_dynamodb, assess_dynamodb_with_quotes, classify_batch, current_recommendations,
    evidence_reference, priced_amount_text, recommendations, savings_input,
};

#[cfg(test)]
mod tests {
    include!("wdynamodb01/tests.rs");
}
