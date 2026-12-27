use super::super::construction::{Inventory, arn};
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] =
    &[
        arn("DescribeSavingsPlans", "savingsPlans", "savingsPlanArn")
            .lower()
            .tags("tags")
            .scope(Scope::Account),
    ];
