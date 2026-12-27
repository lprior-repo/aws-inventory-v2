use super::super::construction::{Inventory, key};

pub(super) const CALLS: &[Inventory] = &[
    key("ListRequesterGateways", "gatewayIds", &["$"]).lower(),
    key("ListResponderGateways", "gatewayIds", &["$"]).lower(),
];
