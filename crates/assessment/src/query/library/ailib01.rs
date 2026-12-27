use super::LibraryBuildError;
use super::projection::Subject;
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack, Question};

pub const SUBJECT: Subject = Subject::Instances;

pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(Subject::Instances, schema)
}

pub const QUESTIONS: [Question; 5] = Question::ALL;

pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
