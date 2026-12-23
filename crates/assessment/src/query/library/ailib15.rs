//! Offline inventory questions for native Amazon ECS clusters.
//!
//! ECS cluster status is the catalog-backed native `status` text from DescribeClusters.
//! Questions are admitted only for complete captured ECS-cluster scopes. Complete detail
//! with absent `status` forms an observed NULL group; absent `status` with incomplete
//! detail is unobserved and excluded. Unavailable detail evidence is reported as missing.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as ContainerPack, Question as ContainerQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Containers;

/// Native ECS cluster status field projected for state grouping.
pub const STATE_FIELD_NAME: &str = "status";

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
