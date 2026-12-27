use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListGateways",
        items: "Gateways",
        identity: ResourceIdentity::Arn("GatewayARN"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "ListFileShares",
        items: "FileShareInfoList",
        identity: ResourceIdentity::Arn("FileShareARN"),
        ..Inventory::MARKER_NEXT_REGION
    },
    Inventory {
        operation: "ListFileSystemAssociations",
        items: "FileSystemAssociationSummaryList",
        identity: ResourceIdentity::Arn("FileSystemAssociationARN"),
        ..Inventory::MARKER_NEXT_REGION
    },
    Inventory {
        operation: "ListTapePools",
        items: "PoolInfos",
        identity: ResourceIdentity::Arn("PoolARN"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "ListTapes",
        items: "TapeInfos",
        identity: ResourceIdentity::Arn("TapeARN"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "ListVolumes",
        items: "VolumeInfos",
        identity: ResourceIdentity::Arn("VolumeARN"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeTapeArchives",
        items: "TapeArchives",
        identity: ResourceIdentity::Arn("TapeARN"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "ListAutomaticTapeCreationPolicies",
        items: "AutomaticTapeCreationPolicyInfos",
        identity: ResourceIdentity::Arn("GatewayARN"),
        ..Inventory::NONE_REGION
    },
    Inventory {
        operation: "ListCacheReports",
        items: "CacheReportList",
        identity: ResourceIdentity::Arn("CacheReportARN"),
        tags: Some("Tags"),
        ..Inventory::MARKER_REGION
    },
];
