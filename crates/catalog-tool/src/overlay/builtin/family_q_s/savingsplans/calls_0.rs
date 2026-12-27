use super::super::construction::Inventory;
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] = &[Inventory::arn(
    "DescribeSavingsPlans",
    "savingsPlans",
    "savingsPlanArn",
    Inventory::LOWER_NEXT_REGION,
)
.tags("tags")
.scope(Scope::Account)];
