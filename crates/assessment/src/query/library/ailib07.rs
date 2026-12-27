use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as NatGatewayPack, Question as NatGatewayQuestion};

pub const SUBJECT: Subject = Subject::NatGateways;

pub const QUESTIONS: [Question; 5] = Question::ALL;

pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(Subject::NatGateways, schema)
}

pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
