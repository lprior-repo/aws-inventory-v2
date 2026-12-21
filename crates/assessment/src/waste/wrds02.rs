//! wrds02 — RDS idle reader / unused proxy waste checks. The pure decision
//! core lives in `wrds02/decision.rs` and is used unchanged by the consuming
//! boundary and the Verus root proof.

mod consumer;
mod decision;
#[cfg(test)]
mod tests;

pub use consumer::{
    BatchError, BoundaryOutcome, BoundaryRow, RdsPricingRequest, UnpricedReason, project_batch,
    project_row_public,
};
pub use decision::{
    CheckId, NotAssessedReason, Protection, RdsEvidence, ResourceKind,
};

#[cfg(kani)]
mod kani_proofs;
