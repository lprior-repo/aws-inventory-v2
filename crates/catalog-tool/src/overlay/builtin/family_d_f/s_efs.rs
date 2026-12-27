use super::support::{inventory_rows, karn, kkey, next_token, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "efs",
        inventory_rows! {
            "DescribeFileSystems" => listed("FileSystems", karn("FileSystemArn"), tok2("Marker", "NextMarker"),
                &["FileSystemArn", "OwnerId", "FileSystemId", "LifeCycleState", "Name", "KmsKeyId", "AvailabilityZoneName", "AvailabilityZoneId"])
                .tags("Tags"),
            "DescribeAccessPoints" => bound("AccessPoints", karn("AccessPointArn"),
                next_token(), &[("FileSystemId", "DescribeFileSystems", "FileSystemId")],
                &["AccessPointArn", "Name", "AccessPointId", "FileSystemId", "OwnerId", "LifeCycleState"])
                .tags("Tags"),
            "DescribeReplicationConfigurations" => listed("Replications", karn("SourceFileSystemArn"),
                next_token(),
                &["SourceFileSystemArn", "SourceFileSystemId", "SourceFileSystemOwnerId"]),
            "DescribeMountTargets" => bound("MountTargets", kkey(&["MountTargetId"]),
                tok2("Marker", "NextMarker"), &[("FileSystemId", "DescribeFileSystems", "FileSystemId")],
                &["MountTargetId", "OwnerId", "FileSystemId", "SubnetId", "LifeCycleState", "NetworkInterfaceId", "AvailabilityZoneId", "AvailabilityZoneName", "VpcId"]),
        }?,
        &[super::s_efs_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
    CreateAccessPoint, CreateFileSystem, CreateMountTarget, CreateReplicationConfiguration,
    CreateTags, DeleteAccessPoint, DeleteFileSystem, DeleteFileSystemPolicy, DeleteMountTarget,
    DeleteReplicationConfiguration, DeleteTags, DescribeBackupPolicy, DescribeFileSystemPolicy,
    DescribeLifecycleConfiguration, DescribeTags, ListTagsForResource,
    ModifyMountTargetSecurityGroups, PutAccountPreferences, PutBackupPolicy, PutFileSystemPolicy,
    PutLifecycleConfiguration, TagResource, UntagResource, UpdateFileSystem,
    UpdateFileSystemProtection,
}
