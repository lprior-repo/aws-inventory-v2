//! Offline inventory questions for native Amazon ECS clusters.
//!
//! ECS cluster status is the catalog-backed native `Status` text from DescribeClusters.
//! Questions are admitted only for complete captured ECS-cluster scopes. Complete detail
//! with absent `Status` forms an observed NULL group; absent `Status` with incomplete
//! detail is unobserved and excluded. Unavailable detail evidence is reported as missing.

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
