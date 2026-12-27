use super::support::{entries, karn, kkey, op, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "fsx",
        entries(&[
            op(
                "DescribeBackups",
                "Backups",
                karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&[
                "ResourceARN",
                "BackupId",
                "Type",
                "KmsKeyId",
                "OwnerId",
                "SourceBackupId",
                "ResourceType",
            ]),
            op(
                "DescribeClusterPeers",
                "ClusterPeers",
                karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&[
                "ResourceARN",
                "ClusterPeerId",
                "FileSystemId",
                "PeerClusterName",
            ]),
            op(
                "DescribeSnapmirrorPolicies",
                "SnapmirrorPolicies",
                karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&["ResourceARN", "SnapmirrorPolicyId", "FileSystemId", "Name"]),
            op(
                "DescribeSnapmirrorRelationships",
                "SnapmirrorRelationships",
                karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&[
                "ResourceARN",
                "SnapmirrorRelationshipId",
                "FileSystemId",
                "State",
            ]),
            op(
                "DescribeSnapshotPolicies",
                "SnapshotPolicies",
                karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&["ResourceARN", "SnapshotPolicyId", "FileSystemId", "Name"]),
            op(
                "DescribeStorageVirtualMachinePeers",
                "StorageVirtualMachinePeers",
                karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&[
                "ResourceARN",
                "StorageVirtualMachinePeerId",
                "FileSystemId",
                "StorageVirtualMachineId",
            ]),
            op(
                "DescribeDataRepositoryAssociations",
                "Associations",
                karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&[
                "ResourceARN",
                "AssociationId",
                "FileSystemId",
                "FileCacheId",
            ]),
            op(
                "DescribeFileCaches",
                "FileCaches",
                karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "ResourceARN",
                "OwnerId",
                "FileCacheId",
                "FileCacheType",
                "FileCacheTypeVersion",
                "VpcId",
                "DNSName",
                "KmsKeyId",
            ]),
            op(
                "DescribeFileSystems",
                "FileSystems",
                karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&[
                "ResourceARN",
                "OwnerId",
                "FileSystemId",
                "FileSystemType",
                "StorageType",
                "VpcId",
                "DNSName",
                "KmsKeyId",
                "FileSystemTypeVersion",
                "NetworkType",
            ]),
            op(
                "DescribeS3AccessPointAttachments",
                "S3AccessPointAttachments",
                kkey(&["Name"]),
                tok2("NextToken", "NextToken"),
            )
            .query(&["Name", "Type"]),
            op(
                "DescribeSnapshots",
                "Snapshots",
                karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&["ResourceARN", "SnapshotId", "Name", "VolumeId"]),
            op(
                "DescribeStorageVirtualMachines",
                "StorageVirtualMachines",
                karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&[
                "ResourceARN",
                "FileSystemId",
                "Name",
                "StorageVirtualMachineId",
                "Subtype",
                "UUID",
            ]),
            op(
                "DescribeVolumes",
                "Volumes",
                karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&[
                "ResourceARN",
                "FileSystemId",
                "Name",
                "VolumeId",
                "VolumeType",
            ]),
            op(
                "DescribeDataRepositoryTasks",
                "DataRepositoryTasks",
                karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
            )
            .tags("Tags")
            .query(&[
                "ResourceARN",
                "TaskId",
                "FileSystemId",
                "FileCacheId",
                "Lifecycle",
                "Type",
            ]),
        ])?,
        &[
            super::s_fsx_decisions_0::ENTRIES,
            super::s_fsx_decisions_1::ENTRIES,
        ],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateFileSystemAliases",
    "CancelDataRepositoryTask",
    "CopyBackup",
    "CopySnapshotAndUpdateVolume",
    "CreateAndAttachS3AccessPoint",
    "CreateDataRepositoryAssociation",
    "CreateDataRepositoryTask",
    "CreateFileCache",
    "CreateFileSystem",
    "CreateFileSystemFromBackup",
    "CreateSnapshot",
    "CreateStorageVirtualMachine",
    "CreateVolume",
    "CreateVolumeFromBackup",
    "DeleteBackup",
    "DeleteDataRepositoryAssociation",
    "DeleteFileCache",
    "DeleteFileSystem",
    "DeleteSnapshot",
    "DeleteStorageVirtualMachine",
    "DeleteVolume",
    "DescribeFileSystemAliases",
    "DetachAndDeleteS3AccessPoint",
    "DisassociateFileSystemAliases",
    "ListTagsForResource",
    "ReleaseFileSystemNfsV3Locks",
    "RestoreVolumeFromSnapshot",
    "StartMisconfiguredStateRecovery",
    "TagResource",
    "UntagResource",
    "UpdateDataRepositoryAssociation",
    "UpdateFileCache",
    "UpdateFileSystem",
    "UpdateSnapshot",
    "UpdateStorageVirtualMachine",
    "UpdateVolume",
];
