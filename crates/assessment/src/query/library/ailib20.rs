//! Offline inventory questions for native AWS CloudFormation stacks.
//!
//! `ByState` groups the catalog-backed native `StackStatus` lifecycle value. Raw
//! status text is preserved, including values not yet recognized by this client;
//! an absent status is evidence only when the captured detail is complete.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as StackPack, Question as StackQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Stacks;

/// Native CloudFormation status field used for lifecycle grouping.
pub const STATE_FIELD_NAME: &str = "StackStatus";

/// The five named questions registered for native CloudFormation stacks.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Build the five validated, kind-bound CloudFormation stack questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// Register the five named CloudFormation stack questions.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
