use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[Inventory {
    operation: "ListAppMonitors",
    items: "AppMonitorSummaries",
    identity: ResourceIdentity::Key(&["Id"]),
    ..Inventory::NEXT_REGION
}];
