//! Offline inventory questions for native EC2 volumes.
//!
//! Resource identity comes from the captured resource key. Volume state is read
//! from the catalog-backed native field path `Volume.State` (`FieldId(26130)`).

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as VolumePack, Question as VolumeQuestion};

/// Build the five validated, kind-bound EC2 volume questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(Subject::Volumes, schema)
}

/// The five named questions registered for native EC2 volumes.
pub const QUESTIONS: [Question; 5] = Question::ALL;
