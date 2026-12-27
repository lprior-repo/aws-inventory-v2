use super::support::{inventory_rows, karn, kkey, reviewed_with_model_deferrals, tok};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "docdb-elastic",
        inventory_rows! {
            "ListClusters" => listed("clusters", karn("clusterArn"), tok("nextToken"),
                &["clusterArn", "clusterName", "status"]),
            "ListClusterSnapshots" => bound("snapshots", karn("snapshotArn"), tok("nextToken"),
                &[("clusterArn", "ListClusters", "clusterArn")], &["snapshotArn", "snapshotName", "status"]),
            "ListPendingMaintenanceActions" => listed("resourcePendingMaintenanceActions",
                kkey(&["resourceArn"]), tok("nextToken"), &["resourceArn"]),
        }?,
        &[],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    ApplyPendingMaintenanceAction, CopyClusterSnapshot, CreateCluster, CreateClusterSnapshot,
    DeleteCluster, DeleteClusterSnapshot, GetCluster, GetClusterSnapshot,
    GetPendingMaintenanceAction, ListTagsForResource, RestoreClusterFromSnapshot, StartCluster,
    StopCluster, TagResource, UntagResource, UpdateCluster,
}
