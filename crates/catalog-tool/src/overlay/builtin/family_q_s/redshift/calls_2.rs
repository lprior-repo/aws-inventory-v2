use super::super::construction::{Inventory, key};

pub(super) const CALLS: &[Inventory] = &[
    key(
        "DescribeClusterDbRevisions",
        "ClusterDbRevisions",
        &["ClusterIdentifier"],
    )
    .marker(),
    key("ListRecommendations", "Recommendations", &["Id"]).marker(),
];
