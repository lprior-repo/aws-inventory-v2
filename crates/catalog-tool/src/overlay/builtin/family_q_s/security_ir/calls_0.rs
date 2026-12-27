use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[Inventory::arn(
    "ListMemberships",
    "items",
    "membershipArn",
    Inventory::LOWER_NEXT_REGION,
)];
