//! Offline inventory questions for native EC2 NAT gateways.
//!
//! NAT gateway identity comes from the captured resource key; the native
//! `State` field is projected from its catalog-derived path.

use super::{InventoryPack, LibraryBuildError, Question};
use super::projection::Subject;
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as NatGatewayPack, Question as NatGatewayQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::NatGateways;

/// The five named questions registered for native NAT gateways.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Build the five validated, kind-bound NAT gateway questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(Subject::NatGateways, schema)
}

/// Register the five named NAT gateway questions.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
