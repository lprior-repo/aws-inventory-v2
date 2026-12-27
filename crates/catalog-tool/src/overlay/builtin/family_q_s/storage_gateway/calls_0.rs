use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListGateways", "Gateways", "GatewayARN").marker(),
    arn("ListFileShares", "FileShareInfoList", "FileShareARN").marker_next(),
    arn(
        "ListFileSystemAssociations",
        "FileSystemAssociationSummaryList",
        "FileSystemAssociationARN",
    )
    .marker_next(),
    arn("ListTapePools", "PoolInfos", "PoolARN").marker(),
    arn("ListTapes", "TapeInfos", "TapeARN").marker(),
    arn("ListVolumes", "VolumeInfos", "VolumeARN").marker(),
    arn("DescribeTapeArchives", "TapeArchives", "TapeARN").marker(),
    arn(
        "ListAutomaticTapeCreationPolicies",
        "AutomaticTapeCreationPolicyInfos",
        "GatewayARN",
    )
    .none(),
    arn("ListCacheReports", "CacheReportList", "CacheReportARN")
        .marker()
        .tags("Tags"),
];
