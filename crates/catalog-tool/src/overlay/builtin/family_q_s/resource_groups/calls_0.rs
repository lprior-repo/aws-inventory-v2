use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListGroups",
        items: "GroupIdentifiers",
        identity: ResourceIdentity::Arn("GroupArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListTagSyncTasks",
        items: "TagSyncTasks",
        identity: ResourceIdentity::Arn("TaskArn"),
        ..Inventory::NEXT_REGION
    },
];
