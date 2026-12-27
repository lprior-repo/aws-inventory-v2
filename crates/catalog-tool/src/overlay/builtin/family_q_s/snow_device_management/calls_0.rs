use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListDevices",
        items: "devices",
        identity: ResourceIdentity::Arn("managedDeviceArn"),
        tags: Some("tags"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListTasks",
        items: "tasks",
        identity: ResourceIdentity::Arn("taskArn"),
        tags: Some("tags"),
        ..Inventory::LOWER_NEXT_REGION
    },
];
