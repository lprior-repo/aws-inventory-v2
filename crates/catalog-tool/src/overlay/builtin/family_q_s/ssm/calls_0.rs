use super::super::construction::{Input, Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    key(
        "DescribeInstanceInformation",
        "InstanceInformationList",
        &["InstanceId"],
    ),
    key(
        "DescribeMaintenanceWindows",
        "WindowIdentities",
        &["WindowId"],
    ),
    key("DescribeParameters", "Parameters", &["Name"]),
    key(
        "DescribePatchBaselines",
        "BaselineIdentities",
        &["BaselineId"],
    )
    .input(&[Input::Filter("Filters", "Key", "OWNER", &["Self"])]),
    key("ListAssociations", "Associations", &["AssociationId"]),
    arn("ListOpsMetadata", "OpsMetadataList", "OpsMetadataArn"),
    key(
        "ListResourceDataSync",
        "ResourceDataSyncItems",
        &["SyncName", "SyncType"],
    ),
    key("DescribeActivations", "ActivationList", &["ActivationId"]).tags("Tags"),
    key(
        "ListCloudConnectors",
        "CloudConnectors",
        &["CloudConnectorId"],
    ),
    key(
        "DescribeInventoryDeletions",
        "InventoryDeletions",
        &["DeletionId"],
    ),
];
