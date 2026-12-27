use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[Inventory {
    operation: "ListRequestedServiceQuotaChangeHistory",
    items: "RequestedQuotas",
    identity: ResourceIdentity::Key(&["Id"]),
    input: &[Input::String("QuotaRequestedAtLevel", "ALL")],
    ..Inventory::NEXT_REGION
}];
