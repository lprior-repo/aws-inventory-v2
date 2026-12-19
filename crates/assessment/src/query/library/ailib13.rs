//! Offline inventory questions for native Amazon SQS queues.
//!
//! Queue state is the catalog-backed FIFO classification (`fifo` or `standard`),
//! not message availability or queue lifecycle. SQL reads only complete captured
//! queue scopes admitted by the shared coverage predicate.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as QueuePack, Question as QueueQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Queues;

/// Build the five validated, kind-bound Amazon SQS queue questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// The five named questions registered for native Amazon SQS queues.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Construct the queue question set with its stable catalog query names.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
