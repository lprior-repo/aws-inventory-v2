use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::key(
        "ListResolverConfigs",
        "ResolverConfigs",
        &["Id"],
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListResolverDnssecConfigs",
        "ResolverDnssecConfigs",
        &["Id"],
        Inventory::NEXT_REGION,
    ),
];
