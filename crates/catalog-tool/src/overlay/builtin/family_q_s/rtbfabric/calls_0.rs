use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::key(
        "ListRequesterGateways",
        "gatewayIds",
        &["$"],
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::key(
        "ListResponderGateways",
        "gatewayIds",
        &["$"],
        Inventory::LOWER_NEXT_REGION,
    ),
];
