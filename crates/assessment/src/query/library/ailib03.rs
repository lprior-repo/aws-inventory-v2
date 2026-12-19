//! Offline inventory questions for native EC2 snapshots.
//!
//! Snapshot identity comes from the captured resource key (`SnapshotId`); the
//! native EC2 `State` text field is projected only from its catalog field path.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as SnapshotPack, Question as SnapshotQuestion};

/// Build the five validated, kind-bound EC2 snapshot questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(Subject::Snapshots, schema)
}

/// The five named questions registered for native EC2 snapshots.
pub const QUESTIONS: [Question; 5] = Question::ALL;
