use super::super::construction::{Input, Inventory, key};

pub(super) const CALLS: &[Inventory] = &[key(
    "ListRequestedServiceQuotaChangeHistory",
    "RequestedQuotas",
    &["Id"],
)
.input(&[Input::String("QuotaRequestedAtLevel", "ALL")])];
