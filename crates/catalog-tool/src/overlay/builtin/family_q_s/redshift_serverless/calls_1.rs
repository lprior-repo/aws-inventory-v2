use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListSnapshotCopyConfigurations",
        items: "snapshotCopyConfigurations",
        identity: ResourceIdentity::Arn("snapshotCopyConfigurationArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListTableRestoreStatus",
        items: "tableRestoreStatuses",
        identity: ResourceIdentity::Key(&["tableRestoreRequestId"]),
        ..Inventory::LOWER_NEXT_REGION
    },
];
