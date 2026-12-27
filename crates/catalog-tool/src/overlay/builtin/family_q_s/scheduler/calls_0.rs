use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListScheduleGroups",
        items: "ScheduleGroups",
        identity: ResourceIdentity::Arn("Arn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListSchedules",
        items: "Schedules",
        identity: ResourceIdentity::Arn("Arn"),
        ..Inventory::NEXT_REGION
    },
];
