use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[Inventory {
    operation: "ListApplications",
    items: "applications",
    identity: ResourceIdentity::Key(&["applicationId"]),
    ..Inventory::LOWER_NEXT_REGION
}];
