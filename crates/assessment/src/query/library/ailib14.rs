//! Offline inventory questions for native Amazon SNS topics.
//!
//! Topic state is the catalog-backed FIFO classification (`fifo` or `standard`),
//! not subscription status or lifecycle. SQL reads only complete captured topic
//! scopes admitted by the shared coverage predicate.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as TopicsPack, Question as TopicsQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Topics;

/// Build the five validated, kind-bound Amazon SNS topic questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// The five named questions registered for native Amazon SNS topics.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Construct the topic question set with stable catalog query names.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
