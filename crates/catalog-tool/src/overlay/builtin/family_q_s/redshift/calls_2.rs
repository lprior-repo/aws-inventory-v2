use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::key(
        "DescribeClusterDbRevisions",
        "ClusterDbRevisions",
        &["ClusterIdentifier"],
        Inventory::MARKER_REGION,
    ),
    Inventory::key(
        "ListRecommendations",
        "Recommendations",
        &["Id"],
        Inventory::MARKER_REGION,
    ),
];
