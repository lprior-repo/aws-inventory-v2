use super::super::construction::{Inventory, key};

pub(super) const CALLS: &[Inventory] = &[
    key("ListClusters", "ClusterListEntries", &["ClusterId"]),
    key(
        "ListLongTermPricing",
        "LongTermPricingEntries",
        &["LongTermPricingId"],
    ),
];
