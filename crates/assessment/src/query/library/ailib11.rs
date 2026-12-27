use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as BucketPack, Question as BucketQuestion};

pub const SUBJECT: Subject = Subject::Buckets;

pub const STATE_FIELD_NAME: &str = "BucketRegion";

pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

pub const QUESTIONS: [Question; 5] = Question::ALL;

pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
