//! Offline inventory questions for native AWS Lambda functions.
//!
//! Identity is the captured canonical FunctionArn. State is projected from the
//! catalog-backed native `State` text field; the shared runner admits SQL only
//! for complete captured function scopes.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as FunctionsPack, Question as FunctionsQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Functions;

/// Build the five validated, kind-bound Lambda function questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// The five named questions registered for native Lambda functions.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Construct the Lambda function question set with stable catalog query names.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
