use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[Inventory::arn(
    "ListLinkedWhatsAppBusinessAccounts",
    "linkedAccounts",
    "arn",
    Inventory::LOWER_NEXT_REGION,
)];
