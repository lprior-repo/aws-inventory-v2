//! Offline inventory questions for native AWS Certificate Manager certificates.
//!
//! The state-shaped question groups the native ACM `Status` lifecycle field;
//! it does not infer validity, expiry, or renewal. Missing field evidence is
//! excluded from state grouping, while certificate identity is the captured ARN.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as CertificatePack, Question as CertificateQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Certificates;

/// Native ACM lifecycle status field grouped by the state question.
pub const STATE_FIELD_NAME: &str = "Status";

/// Build the five validated, kind-bound ACM certificate questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// The five named questions registered for native ACM certificates.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Construct the certificate question set with its stable catalog query names.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
