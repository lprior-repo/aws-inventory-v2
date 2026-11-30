use super::support::{arn, bound, inventory, queried, reviewed_with_model_deferrals, token};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "docdb-elastic",
        vec![
            queried(
                inventory(
                    "ListClusters",
                    "clusters",
                    arn("clusterArn")?,
                    token("nextToken", "nextToken")?,
                )?,
                &["clusterArn", "clusterName", "status"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListClusterSnapshots",
                        "snapshots",
                        arn("snapshotArn")?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("clusterArn", "ListClusters", "clusterArn")],
                )?,
                &["snapshotArn", "snapshotName", "status"],
            )?,
        ],
        &[super::s_docdb_elastic_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "ApplyPendingMaintenanceAction",
    "CopyClusterSnapshot",
    "CreateCluster",
    "CreateClusterSnapshot",
    "DeleteCluster",
    "DeleteClusterSnapshot",
    "GetCluster",
    "GetClusterSnapshot",
    "GetPendingMaintenanceAction",
    "ListTagsForResource",
    "RestoreClusterFromSnapshot",
    "StartCluster",
    "StopCluster",
    "TagResource",
    "UntagResource",
    "UpdateCluster",
];
