use super::super::construction::{Inventory, ResourceIdentity};
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] = &[Inventory {
    operation: "DescribeSavingsPlans",
    items: "savingsPlans",
    identity: ResourceIdentity::Arn("savingsPlanArn"),
    scope: Scope::Account,
    tags: Some("tags"),
    ..Inventory::LOWER_NEXT_REGION
}];
