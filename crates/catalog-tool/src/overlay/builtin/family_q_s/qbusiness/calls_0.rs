use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[Inventory::key(
    "ListApplications",
    "applications",
    &["applicationId"],
    Inventory::LOWER_NEXT_REGION,
)];
