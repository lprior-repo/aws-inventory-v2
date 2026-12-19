//! Offline inventory questions for native Amazon S3 buckets.
//!
//! S3 `ListBuckets` exposes bucket location (`BucketRegion`) but no bucket
//! lifecycle state. The shared state-shaped query therefore groups this observed
//! native location field; it must not be interpreted as lifecycle status.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as BucketPack, Question as BucketQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Buckets;

/// The native ListBuckets field used by the shared state grouping projection.
pub const STATE_FIELD_NAME: &str = "BucketRegion";

/// Build the five validated, kind-bound Amazon S3 bucket questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// The five named questions registered for native Amazon S3 buckets.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Construct the bucket question set with its stable catalog query names.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
