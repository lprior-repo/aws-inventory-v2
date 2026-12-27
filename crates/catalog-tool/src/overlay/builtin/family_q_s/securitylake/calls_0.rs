use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] =
    &[arn("ListSubscribers", "subscribers", "subscriberArn").lower()];
