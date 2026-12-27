use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListSnapshotCopyConfigurations",
        "snapshotCopyConfigurations",
        "snapshotCopyConfigurationArn",
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::key(
        "ListTableRestoreStatus",
        "tableRestoreStatuses",
        &["tableRestoreRequestId"],
        Inventory::LOWER_NEXT_REGION,
    ),
];
