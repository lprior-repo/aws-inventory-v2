use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as StackPack, Question as StackQuestion};

pub const SUBJECT: Subject = Subject::Stacks;

pub const STATE_FIELD_NAME: &str = "StackStatus";

pub const QUESTIONS: [Question; 5] = Question::ALL;

pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
