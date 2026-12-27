use super::support::{entries, karn, kkey, op, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "efs",
        entries(&[
            op(
                "DescribeFileSystems",
                "FileSystems",
                karn("FileSystemArn"),
                tok2("Marker", "NextMarker"),
            )
            .tags("Tags")
            .query(&[
                "FileSystemArn",
                "OwnerId",
                "FileSystemId",
                "LifeCycleState",
                "Name",
                "KmsKeyId",
                "AvailabilityZoneName",
                "AvailabilityZoneId",
            ]),
            op(
                "DescribeAccessPoints",
                "AccessPoints",
                karn("AccessPointArn"),
                tok2("NextToken", "NextToken"),
            )
            .bind(&[("FileSystemId", "DescribeFileSystems", "FileSystemId")])
            .tags("Tags")
            .query(&[
                "AccessPointArn",
                "Name",
                "AccessPointId",
                "FileSystemId",
                "OwnerId",
                "LifeCycleState",
            ]),
            op(
                "DescribeReplicationConfigurations",
                "Replications",
                karn("SourceFileSystemArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "SourceFileSystemArn",
                "SourceFileSystemId",
                "SourceFileSystemOwnerId",
            ]),
            op(
                "DescribeMountTargets",
                "MountTargets",
                kkey(&["MountTargetId"]),
                tok2("Marker", "NextMarker"),
            )
            .bind(&[("FileSystemId", "DescribeFileSystems", "FileSystemId")])
            .query(&[
                "MountTargetId",
                "OwnerId",
                "FileSystemId",
                "SubnetId",
                "LifeCycleState",
                "NetworkInterfaceId",
                "AvailabilityZoneId",
                "AvailabilityZoneName",
                "VpcId",
            ]),
        ])?,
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
