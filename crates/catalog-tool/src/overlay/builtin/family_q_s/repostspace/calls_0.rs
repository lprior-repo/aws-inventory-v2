use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[Inventory {
    operation: "ListSpaces",
    items: "spaces",
    identity: ResourceIdentity::Arn("arn"),
    ..Inventory::LOWER_NEXT_REGION
}];
