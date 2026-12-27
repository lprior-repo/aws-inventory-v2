use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as BackupPack, Question as BackupQuestion};

pub const SUBJECT: Subject = Subject::Backups;

pub const STATE_FIELD_NAME: &str = "VaultType";

pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

pub const QUESTIONS: [Question; 5] = Question::ALL;

pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
