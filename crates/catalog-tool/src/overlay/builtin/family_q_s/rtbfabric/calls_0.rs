use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListRequesterGateways",
        items: "gatewayIds",
        identity: ResourceIdentity::Key(&["$"]),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListResponderGateways",
        items: "gatewayIds",
        identity: ResourceIdentity::Key(&["$"]),
        ..Inventory::LOWER_NEXT_REGION
    },
];
