//! Offline inventory questions for native EC2 instances.
//!
//! Native instance identity comes from the captured resource key, while instance
//! state is projected from the catalog field path `Instance.State.Name`.

use super::LibraryBuildError;
use super::projection::Subject;
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack, Question};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Instances;

/// Build the five validated, kind-bound instance questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(Subject::Instances, schema)
}

/// The five named questions registered for native instances.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Construct the instances question set with its stable catalog query names.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
