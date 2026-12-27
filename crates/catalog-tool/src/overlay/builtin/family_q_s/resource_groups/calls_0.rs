use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListGroups", "GroupIdentifiers", "GroupArn"),
    arn("ListTagSyncTasks", "TagSyncTasks", "TaskArn"),
];
