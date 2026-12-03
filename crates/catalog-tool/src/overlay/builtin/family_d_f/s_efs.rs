use super::support::{
    arn, arn_paged, bound, inventory, key, queried, reviewed_with_model_deferrals, tagged, token,
};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "efs",
        vec![
            queried(
                tagged(
                    inventory(
                        "DescribeFileSystems",
                        "FileSystems",
                        arn("FileSystemArn")?,
                        token("Marker", "NextMarker")?,
                    )?,
                    "Tags",
                )?,
                &[
                    "FileSystemArn",
                    "OwnerId",
                    "FileSystemId",
                    "LifeCycleState",
                    "Name",
                    "KmsKeyId",
                    "AvailabilityZoneName",
                    "AvailabilityZoneId",
                ],
            )?,
            queried(
                tagged(
                    bound(
                        arn_paged(
                            "DescribeAccessPoints",
                            "AccessPoints",
                            "AccessPointArn",
                            "NextToken",
                        )?,
                        &[("FileSystemId", "DescribeFileSystems", "FileSystemId")],
                    )?,
                    "Tags",
                )?,
                &[
                    "AccessPointArn",
                    "Name",
                    "AccessPointId",
                    "FileSystemId",
                    "OwnerId",
                    "LifeCycleState",
                ],
            )?,
            queried(
                arn_paged(
                    "DescribeReplicationConfigurations",
                    "Replications",
                    "SourceFileSystemArn",
                    "NextToken",
                )?,
                &[
                    "SourceFileSystemArn",
                    "SourceFileSystemId",
                    "SourceFileSystemOwnerId",
                ],
            )?,
            queried(
                bound(
                    inventory(
                        "DescribeMountTargets",
                        "MountTargets",
                        key(&["MountTargetId"])?,
                        token("Marker", "NextMarker")?,
                    )?,
                    &[("FileSystemId", "DescribeFileSystems", "FileSystemId")],
                )?,
                &[
                    "MountTargetId",
                    "OwnerId",
                    "FileSystemId",
                    "SubnetId",
                    "LifeCycleState",
                    "NetworkInterfaceId",
                    "AvailabilityZoneId",
                    "AvailabilityZoneName",
                    "VpcId",
                ],
            )?,
        ],
        &[super::s_efs_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateAccessPoint",
    "CreateFileSystem",
    "CreateMountTarget",
    "CreateReplicationConfiguration",
    "CreateTags",
    "DeleteAccessPoint",
    "DeleteFileSystem",
    "DeleteFileSystemPolicy",
    "DeleteMountTarget",
    "DeleteReplicationConfiguration",
    "DeleteTags",
    "DescribeBackupPolicy",
    "DescribeFileSystemPolicy",
    "DescribeLifecycleConfiguration",
    "DescribeTags",
    "ListTagsForResource",
    "ModifyMountTargetSecurityGroups",
    "PutAccountPreferences",
    "PutBackupPolicy",
    "PutFileSystemPolicy",
    "PutLifecycleConfiguration",
    "TagResource",
    "UntagResource",
    "UpdateFileSystem",
    "UpdateFileSystemProtection",
];
