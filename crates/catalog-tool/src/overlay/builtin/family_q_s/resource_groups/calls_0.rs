use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListGroups",
        "GroupIdentifiers",
        "GroupArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListTagSyncTasks",
        "TagSyncTasks",
        "TaskArn",
        Inventory::NEXT_REGION,
    ),
];
