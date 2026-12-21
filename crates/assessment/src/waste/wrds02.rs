mod consumer;
mod decision;
#[cfg(test)]
mod tests;

#[cfg(not(inventory_verus))]
pub use consumer::{
    BatchError, BoundBoundaryOutcome, BoundaryBindingError, RdsPricingRequest, RecommendationError,
};
pub use consumer::{BoundaryOutcome, BoundaryRow, UnpricedReason};
#[cfg(not(inventory_verus))]
pub use consumer::{project_batch, project_row_public};
pub use decision::{CheckId, NotAssessedReason, Protection, RdsEvidence, ResourceKind};

#[cfg(kani)]
mod kani_proofs;
