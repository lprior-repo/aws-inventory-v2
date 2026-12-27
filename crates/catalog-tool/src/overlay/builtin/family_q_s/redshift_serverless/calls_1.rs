use super::super::construction::{Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn(
        "ListSnapshotCopyConfigurations",
        "snapshotCopyConfigurations",
        "snapshotCopyConfigurationArn",
    )
    .lower(),
    key(
        "ListTableRestoreStatus",
        "tableRestoreStatuses",
        &["tableRestoreRequestId"],
    )
    .lower(),
];
