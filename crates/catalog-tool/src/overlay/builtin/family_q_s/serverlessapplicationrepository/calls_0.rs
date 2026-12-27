use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[Inventory::arn(
    "ListApplications",
    "Applications",
    "ApplicationId",
    Inventory::NEXT_REGION,
)];
