//! Offline inventory questions for native EC2 VPC endpoints.
//!
//! Endpoint state is the catalog-backed native `State` text field. Endpoint
//! identity is the captured native `VpcEndpointId` resource key; lifecycle
//! evidence is not inferred from identifiers or from missing detail records.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as EndpointPack, Question as EndpointQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Endpoints;

/// Native EC2 VPC endpoint state field used for state grouping.
pub const STATE_FIELD_NAME: &str = "State";

/// Build the five validated, kind-bound VPC endpoint questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// The five named questions registered for native EC2 VPC endpoints.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Construct the endpoint question set with its stable catalog query names.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
