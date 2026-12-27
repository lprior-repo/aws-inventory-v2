use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[Inventory::arn(
    "ListSpaces",
    "spaces",
    "arn",
    Inventory::LOWER_NEXT_REGION,
)];
