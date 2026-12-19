//! Offline inventory questions for native Elastic Load Balancing v2 load balancers.
//!
//! The native identity is the captured `LoadBalancerArn`; state is projected
//! from the catalog-backed nested `State.Code` text path. The shared library
//! registers the five kind-bound queries and rejects incomplete scope evidence.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as LoadBalancerPack, Question as LoadBalancerQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::LoadBalancers;

/// Build the five validated, kind-bound load-balancer questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// The five named questions registered for native load balancers.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Construct the load-balancer question set with stable catalog query names.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
