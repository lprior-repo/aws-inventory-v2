use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[Inventory {
    operation: "ListSubscribers",
    items: "subscribers",
    identity: ResourceIdentity::Arn("subscriberArn"),
    ..Inventory::LOWER_NEXT_REGION
}];
