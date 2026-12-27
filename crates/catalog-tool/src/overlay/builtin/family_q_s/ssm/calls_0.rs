use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "DescribeInstanceInformation",
        items: "InstanceInformationList",
        identity: ResourceIdentity::Key(&["InstanceId"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "DescribeMaintenanceWindows",
        items: "WindowIdentities",
        identity: ResourceIdentity::Key(&["WindowId"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "DescribeParameters",
        items: "Parameters",
        identity: ResourceIdentity::Key(&["Name"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "DescribePatchBaselines",
        items: "BaselineIdentities",
        identity: ResourceIdentity::Key(&["BaselineId"]),
        input: &[Input::Filter("Filters", "Key", "OWNER", &["Self"])],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAssociations",
        items: "Associations",
        identity: ResourceIdentity::Key(&["AssociationId"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListOpsMetadata",
        items: "OpsMetadataList",
        identity: ResourceIdentity::Arn("OpsMetadataArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListResourceDataSync",
        items: "ResourceDataSyncItems",
        identity: ResourceIdentity::Key(&["SyncName", "SyncType"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "DescribeActivations",
        items: "ActivationList",
        identity: ResourceIdentity::Key(&["ActivationId"]),
        tags: Some("Tags"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListCloudConnectors",
        items: "CloudConnectors",
        identity: ResourceIdentity::Key(&["CloudConnectorId"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "DescribeInventoryDeletions",
        items: "InventoryDeletions",
        identity: ResourceIdentity::Key(&["DeletionId"]),
        ..Inventory::NEXT_REGION
    },
];
