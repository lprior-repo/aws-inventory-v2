use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[Inventory::key(
    "ListAppMonitors",
    "AppMonitorSummaries",
    &["Id"],
    Inventory::NEXT_REGION,
)];
