use super::support::{Review, inventory_rows, karn, kkey, next_token, tok2};

service_policy! {
    "efs", inventory_rows! {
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
    }?;
    defer {
        DescribeAccountPreferences => Review::Summary("Returns the account preferences settings for the Amazon Web Services account associated with the user making the request, in the current Amazon Web Services Region."),
        DescribeMountTargetSecurityGroups => Review::Custom("SecurityGroups contains only strings; response lacks MountTargetId. Runtime identity cannot include bound request parent, so associations would alias across mount targets.", "Returns the security groups currently in effect for a mount target."),
    }
    model: MODEL_DEFERRALS;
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
