use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListClusters",
        items: "ClusterListEntries",
        identity: ResourceIdentity::Key(&["ClusterId"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListLongTermPricing",
        items: "LongTermPricingEntries",
        identity: ResourceIdentity::Key(&["LongTermPricingId"]),
        ..Inventory::NEXT_REGION
    },
];
