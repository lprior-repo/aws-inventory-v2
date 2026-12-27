use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListResolverConfigs",
        items: "ResolverConfigs",
        identity: ResourceIdentity::Key(&["Id"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListResolverDnssecConfigs",
        items: "ResolverDnssecConfigs",
        identity: ResourceIdentity::Key(&["Id"]),
        ..Inventory::NEXT_REGION
    },
];
