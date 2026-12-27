use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListDevices", "devices", "managedDeviceArn")
        .lower()
        .tags("tags"),
    arn("ListTasks", "tasks", "taskArn").lower().tags("tags"),
];
