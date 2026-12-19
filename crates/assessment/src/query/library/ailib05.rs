//! Offline inventory questions for native EC2 subnets.
//!
//! Subnet identity comes from the captured native `SubnetId`; the native `State`
//! value is projected only from its catalog-backed field path.

use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;
use super::projection::Subject;

pub use super::{Question as SubnetQuestion, InventoryPack as SubnetPack};

/// Build the five validated, kind-bound EC2 subnet questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(Subject::Subnets, schema)
}

/// The five named questions registered for native EC2 subnets.
pub const QUESTIONS: [Question; 5] = Question::ALL;
