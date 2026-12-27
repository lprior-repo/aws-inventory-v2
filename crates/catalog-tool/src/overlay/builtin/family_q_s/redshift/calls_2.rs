use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "DescribeClusterDbRevisions",
        items: "ClusterDbRevisions",
        identity: ResourceIdentity::Key(&["ClusterIdentifier"]),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "ListRecommendations",
        items: "Recommendations",
        identity: ResourceIdentity::Key(&["Id"]),
        ..Inventory::MARKER_REGION
    },
];
