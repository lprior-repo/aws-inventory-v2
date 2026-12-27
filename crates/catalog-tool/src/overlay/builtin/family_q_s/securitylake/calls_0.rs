use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[Inventory::arn(
    "ListSubscribers",
    "subscribers",
    "subscriberArn",
    Inventory::LOWER_NEXT_REGION,
)];
