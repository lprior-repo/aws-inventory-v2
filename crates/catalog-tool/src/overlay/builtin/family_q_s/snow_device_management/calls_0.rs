use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListDevices",
        "devices",
        "managedDeviceArn",
        Inventory::LOWER_NEXT_REGION,
    )
    .tags("tags"),
    Inventory::arn(
        "ListTasks",
        "tasks",
        "taskArn",
        Inventory::LOWER_NEXT_REGION,
    )
    .tags("tags"),
];
