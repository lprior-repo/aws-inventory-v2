use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[Inventory {
    operation: "ListMemberships",
    items: "items",
    identity: ResourceIdentity::Arn("membershipArn"),
    ..Inventory::LOWER_NEXT_REGION
}];
