//! Offline inventory questions for native Amazon CloudWatch Logs log groups.
//!
//! The inventory's query-state classification is the observed native
//! `logGroupClass` storage class (`STANDARD`, `INFREQUENT_ACCESS`, or
//! `DELIVERY`), not log-group lifecycle status. Names and classes are read from
//! catalog-backed native fields; identities remain the captured resource keys.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as LogGroupPack, Question as LogGroupQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::LogGroups;

/// Native CloudWatch Logs storage class field used by state grouping.
pub const STATE_FIELD_NAME: &str = "logGroupClass";

/// Build the five validated, kind-bound CloudWatch Logs log-group questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// The five named questions registered for native CloudWatch Logs log groups.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Construct the log-group question set with its stable catalog query names.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
