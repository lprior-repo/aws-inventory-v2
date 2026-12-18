//! Offline inventory questions for native Amazon ECS clusters.
//!
//! Cluster state is the catalog-backed `status` text returned by DescribeClusters.
//! Queries apply only to complete captured ECS-cluster scopes admitted by the shared
//! coverage predicate; status evidence that is unavailable is not grouped.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as ContainerPack, Question as ContainerQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Containers;

/// The five named questions registered for native Amazon ECS clusters.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Build the five validated, kind-bound Amazon ECS cluster questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// Register the five named Amazon ECS cluster questions.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
