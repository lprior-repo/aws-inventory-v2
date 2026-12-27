use super::super::construction::{Inventory, key};

pub(super) const CALLS: &[Inventory] = &[
    key("ListResolverConfigs", "ResolverConfigs", &["Id"]),
    key(
        "ListResolverDnssecConfigs",
        "ResolverDnssecConfigs",
        &["Id"],
    ),
];
