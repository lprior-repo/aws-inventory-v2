use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::key(
        "ListClusters",
        "ClusterListEntries",
        &["ClusterId"],
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListLongTermPricing",
        "LongTermPricingEntries",
        &["LongTermPricingId"],
        Inventory::NEXT_REGION,
    ),
];
