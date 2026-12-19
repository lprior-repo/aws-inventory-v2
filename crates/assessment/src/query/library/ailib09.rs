//! Offline inventory questions for native Amazon RDS DB instances.
//!
//! Identity is the captured native DBInstanceIdentifier. State is projected from
//! the catalog-backed DBInstanceStatus text field; SQL runs only over complete
//! captured scopes admitted by the shared coverage predicate.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as DatabasePack, Question as DatabaseQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Databases;

/// Build the five validated, kind-bound Amazon RDS DB instance questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// The five named questions registered for native Amazon RDS DB instances.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Construct the database question set with its stable catalog query names.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
