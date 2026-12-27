use super::support::{entries, karn, kkey, op, reviewed_with_model_deferrals, tok};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "docdb-elastic",
        entries(&[
            op(
                "ListClusters",
                "clusters",
                karn("clusterArn"),
                tok("nextToken"),
            )
            .query(&["clusterArn", "clusterName", "status"]),
            op(
                "ListClusterSnapshots",
                "snapshots",
                karn("snapshotArn"),
                tok("nextToken"),
            )
            .bind(&[("clusterArn", "ListClusters", "clusterArn")])
            .query(&["snapshotArn", "snapshotName", "status"]),
            op(
                "ListPendingMaintenanceActions",
                "resourcePendingMaintenanceActions",
                kkey(&["resourceArn"]),
                tok("nextToken"),
            )
            .query(&["resourceArn"]),
        ])?,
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
