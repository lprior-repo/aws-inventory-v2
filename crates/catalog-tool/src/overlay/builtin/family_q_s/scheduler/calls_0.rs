use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListScheduleGroups", "ScheduleGroups", "Arn"),
    arn("ListSchedules", "Schedules", "Arn"),
];
