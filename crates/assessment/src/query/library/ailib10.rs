//! Offline inventory questions for native Amazon EKS clusters.
//!
//! Cluster identity is the captured resource key (`/Name` per the AWS::EKS::Cluster
//! CloudControl schema). The cluster's native `status` text (ACTIVE, CREATING,
//! DELETING, FAILED, UPDATING per DescribeCluster) is projected only through the
//! catalog-backed field named by [`STATE_FIELD_NAME`]; absent or unavailable
//! status evidence is never grouped into a zero row.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as ClustersPack, Question as ClustersQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Clusters;

/// Native EKS cluster status field projected for state grouping.
pub const STATE_FIELD_NAME: &str = "Status";

/// The five named questions registered for native EKS clusters.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Build the five validated, kind-bound EKS cluster questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// Construct the EKS cluster question set with stable catalog query names.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
