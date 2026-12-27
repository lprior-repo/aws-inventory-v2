use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[Inventory {
    operation: "ListApplications",
    items: "Applications",
    identity: ResourceIdentity::Arn("ApplicationId"),
    ..Inventory::NEXT_REGION
}];
