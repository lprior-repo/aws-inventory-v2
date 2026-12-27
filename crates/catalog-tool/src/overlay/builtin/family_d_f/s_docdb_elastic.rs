use super::support::{inventory_rows, karn, kkey, next, reviewed_with_model_deferrals};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "docdb-elastic",
        inventory_rows! {
            "ListClusters" => listed("clusters", karn("clusterArn"), next(),
                &["clusterArn", "clusterName", "status"]),
            "ListClusterSnapshots" => bound("snapshots", karn("snapshotArn"), next(),
                &[("clusterArn", "ListClusters", "clusterArn")], &["snapshotArn", "snapshotName", "status"]),
            "ListPendingMaintenanceActions" => listed("resourcePendingMaintenanceActions",
                kkey(&["resourceArn"]), next(), &["resourceArn"]),
        }?,
        &[],
        &[],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
    ApplyPendingMaintenanceAction, CopyClusterSnapshot, CreateCluster, CreateClusterSnapshot,
    DeleteCluster, DeleteClusterSnapshot, GetCluster, GetClusterSnapshot,
    GetPendingMaintenanceAction, ListTagsForResource, RestoreClusterFromSnapshot, StartCluster,
    StopCluster, TagResource, UntagResource, UpdateCluster,
}
