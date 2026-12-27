use super::support::{inventory_rows, karn, kkey, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "fsx",
        inventory_rows! {
            "DescribeBackups" => listed("Backups", karn("ResourceARN"), tok2("NextToken", "NextToken"),
                &["ResourceARN", "BackupId", "Type", "KmsKeyId", "OwnerId", "SourceBackupId", "ResourceType"])
                .tags("Tags"),
            "DescribeClusterPeers" => listed("ClusterPeers", karn("ResourceARN"), tok2("NextToken", "NextToken"),
                &["ResourceARN", "ClusterPeerId", "FileSystemId", "PeerClusterName"]).tags("Tags"),
            "DescribeSnapmirrorPolicies" => listed("SnapmirrorPolicies", karn("ResourceARN"),
                tok2("NextToken", "NextToken"), &["ResourceARN", "SnapmirrorPolicyId", "FileSystemId", "Name"])
                .tags("Tags"),
            "DescribeSnapmirrorRelationships" => listed("SnapmirrorRelationships", karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
                &["ResourceARN", "SnapmirrorRelationshipId", "FileSystemId", "State"]).tags("Tags"),
            "DescribeSnapshotPolicies" => listed("SnapshotPolicies", karn("ResourceARN"),
                tok2("NextToken", "NextToken"), &["ResourceARN", "SnapshotPolicyId", "FileSystemId", "Name"])
                .tags("Tags"),
            "DescribeStorageVirtualMachinePeers" => listed("StorageVirtualMachinePeers", karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
                &["ResourceARN", "StorageVirtualMachinePeerId", "FileSystemId", "StorageVirtualMachineId"])
                .tags("Tags"),
            "DescribeDataRepositoryAssociations" => listed("Associations", karn("ResourceARN"),
                tok2("NextToken", "NextToken"), &["ResourceARN", "AssociationId", "FileSystemId", "FileCacheId"])
                .tags("Tags"),
            "DescribeFileCaches" => listed("FileCaches", karn("ResourceARN"), tok2("NextToken", "NextToken"),
                &["ResourceARN", "OwnerId", "FileCacheId", "FileCacheType", "FileCacheTypeVersion", "VpcId", "DNSName", "KmsKeyId"]),
            "DescribeFileSystems" => listed("FileSystems", karn("ResourceARN"), tok2("NextToken", "NextToken"),
                &["ResourceARN", "OwnerId", "FileSystemId", "FileSystemType", "StorageType", "VpcId", "DNSName", "KmsKeyId", "FileSystemTypeVersion", "NetworkType"])
                .tags("Tags"),
            "DescribeS3AccessPointAttachments" => listed("S3AccessPointAttachments", kkey(&["Name"]),
                tok2("NextToken", "NextToken"), &["Name", "Type"]),
            "DescribeSnapshots" => listed("Snapshots", karn("ResourceARN"), tok2("NextToken", "NextToken"),
                &["ResourceARN", "SnapshotId", "Name", "VolumeId"]).tags("Tags"),
            "DescribeStorageVirtualMachines" => listed("StorageVirtualMachines", karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
                &["ResourceARN", "FileSystemId", "Name", "StorageVirtualMachineId", "Subtype", "UUID"])
                .tags("Tags"),
            "DescribeVolumes" => listed("Volumes", karn("ResourceARN"), tok2("NextToken", "NextToken"),
                &["ResourceARN", "FileSystemId", "Name", "VolumeId", "VolumeType"]).tags("Tags"),
            "DescribeDataRepositoryTasks" => listed("DataRepositoryTasks", karn("ResourceARN"),
                tok2("NextToken", "NextToken"),
                &["ResourceARN", "TaskId", "FileSystemId", "FileCacheId", "Lifecycle", "Type"]).tags("Tags"),
        }?,
        &[
            super::s_fsx_decisions_0::ENTRIES,
            super::s_fsx_decisions_1::ENTRIES,
        ],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    AssociateFileSystemAliases, CancelDataRepositoryTask, CopyBackup, CopySnapshotAndUpdateVolume,
    CreateAndAttachS3AccessPoint, CreateDataRepositoryAssociation, CreateDataRepositoryTask,
    CreateFileCache, CreateFileSystem, CreateFileSystemFromBackup, CreateSnapshot,
    CreateStorageVirtualMachine, CreateVolume, CreateVolumeFromBackup, DeleteBackup,
    DeleteDataRepositoryAssociation, DeleteFileCache, DeleteFileSystem, DeleteSnapshot,
    DeleteStorageVirtualMachine, DeleteVolume, DescribeFileSystemAliases,
    DetachAndDeleteS3AccessPoint, DisassociateFileSystemAliases, ListTagsForResource,
    ReleaseFileSystemNfsV3Locks, RestoreVolumeFromSnapshot, StartMisconfiguredStateRecovery,
    TagResource, UntagResource, UpdateDataRepositoryAssociation, UpdateFileCache, UpdateFileSystem,
    UpdateSnapshot, UpdateStorageVirtualMachine, UpdateVolume,
}
