use super::support::{inventory_rows, karn, kkey, next};

service_policy! {
    "docdb-elastic", inventory_rows! {
        "ListClusters" => listed("clusters", karn("clusterArn"), next(),
            &["clusterArn", "clusterName", "status"]),
        "ListClusterSnapshots" => bound("snapshots", karn("snapshotArn"), next(),
            &[("clusterArn", "ListClusters", "clusterArn")], &["snapshotArn", "snapshotName", "status"]),
        "ListPendingMaintenanceActions" => listed("resourcePendingMaintenanceActions",
            kkey(&["resourceArn"]), next(), &["resourceArn"]),
    }?;
    model [
        ApplyPendingMaintenanceAction, CopyClusterSnapshot, CreateCluster, CreateClusterSnapshot,
        DeleteCluster, DeleteClusterSnapshot, GetCluster, GetClusterSnapshot,
        GetPendingMaintenanceAction, ListTagsForResource, RestoreClusterFromSnapshot, StartCluster,
        StopCluster, TagResource, UntagResource, UpdateCluster,
    ]
}
