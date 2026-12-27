use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[Inventory {
    operation: "ListLinkedWhatsAppBusinessAccounts",
    items: "linkedAccounts",
    identity: ResourceIdentity::Arn("arn"),
    ..Inventory::LOWER_NEXT_REGION
}];
