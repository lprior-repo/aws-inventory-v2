use super::support::{arn_paged, bound, key_paged, queried, reviewed_with_model_deferrals};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "docdb-elastic",
        vec![
            queried(
                arn_paged("ListClusters", "clusters", "clusterArn", "nextToken")?,
                &["clusterArn", "clusterName", "status"],
            )?,
            queried(
                bound(
                    arn_paged(
                        "ListClusterSnapshots",
                        "snapshots",
                        "snapshotArn",
                        "nextToken",
                    )?,
                    &[("clusterArn", "ListClusters", "clusterArn")],
                )?,
                &["snapshotArn", "snapshotName", "status"],
            )?,
            queried(
                key_paged(
                    "ListPendingMaintenanceActions",
                    "resourcePendingMaintenanceActions",
                    &["resourceArn"],
                    "nextToken",
                )?,
                &["resourceArn"],
            )?,
        ],
        &[],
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
