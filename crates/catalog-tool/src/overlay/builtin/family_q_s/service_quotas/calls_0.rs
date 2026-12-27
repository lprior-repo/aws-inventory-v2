use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[Inventory::key(
    "ListRequestedServiceQuotaChangeHistory",
    "RequestedQuotas",
    &["Id"],
    Inventory::NEXT_REGION,
)
.input(&[Input::String("QuotaRequestedAtLevel", "ALL")])];
