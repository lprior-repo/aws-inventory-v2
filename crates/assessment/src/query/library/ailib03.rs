use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as SnapshotPack, Question as SnapshotQuestion};

pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(Subject::Snapshots, schema)
}

pub const QUESTIONS: [Question; 5] = Question::ALL;
