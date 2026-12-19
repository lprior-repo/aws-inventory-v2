//! Offline inventory questions for native Amazon EKS clusters.
//!
//! Cluster identity comes from the captured resource key. The cluster's native
//! `status` text is projected only through the catalog-backed field named by
//! [`STATE_FIELD_NAME`], and unavailable status evidence is never grouped.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as ClusterPack, Question as ClusterQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Clusters;
/// Native EKS cluster status field projected for state grouping.
pub const STATE_FIELD_NAME: &str = "status";

/// The five named questions registered for native EKS clusters.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Build the five validated, kind-bound EKS cluster questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// Register the five named EKS cluster questions.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
