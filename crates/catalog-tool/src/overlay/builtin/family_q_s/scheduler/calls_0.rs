use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListScheduleGroups",
        "ScheduleGroups",
        "Arn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn("ListSchedules", "Schedules", "Arn", Inventory::NEXT_REGION),
];
