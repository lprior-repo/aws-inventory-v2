//! Offline inventory questions for native EC2 VPCs.
//!
//! Resource identifiers come from the captured native identity (`VpcId`), while
//! state is read from the catalog-backed native `State` field. A missing `State`
//! remains SQL NULL; missing-detail evidence is reported separately.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as VpcPack, Question as VpcQuestion};

/// Build the five validated, kind-bound VPC questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(Subject::Vpcs, schema)
}

/// The five named questions registered for native VPCs.
pub const QUESTIONS: [Question; 5] = Question::ALL;
