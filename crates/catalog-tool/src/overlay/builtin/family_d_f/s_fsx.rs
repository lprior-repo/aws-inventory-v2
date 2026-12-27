use super::support::{Review, inventory_rows, karn, kkey, next_token};

service_policy! {
    "fsx", inventory_rows! {
        "DescribeBackups" => listed("Backups", karn("ResourceARN"), next_token(),
            &["ResourceARN", "BackupId", "Type", "KmsKeyId", "OwnerId", "SourceBackupId", "ResourceType"])
            .tags("Tags"),
        "DescribeClusterPeers" => listed("ClusterPeers", karn("ResourceARN"), next_token(),
            &["ResourceARN", "ClusterPeerId", "FileSystemId", "PeerClusterName"]).tags("Tags"),
        "DescribeSnapmirrorPolicies" => listed("SnapmirrorPolicies", karn("ResourceARN"),
            next_token(), &["ResourceARN", "SnapmirrorPolicyId", "FileSystemId", "Name"])
            .tags("Tags"),
        "DescribeSnapmirrorRelationships" => listed("SnapmirrorRelationships", karn("ResourceARN"),
            next_token(),
            &["ResourceARN", "SnapmirrorRelationshipId", "FileSystemId", "State"]).tags("Tags"),
        "DescribeSnapshotPolicies" => listed("SnapshotPolicies", karn("ResourceARN"),
            next_token(), &["ResourceARN", "SnapshotPolicyId", "FileSystemId", "Name"])
            .tags("Tags"),
        "DescribeStorageVirtualMachinePeers" => listed("StorageVirtualMachinePeers", karn("ResourceARN"),
            next_token(),
            &["ResourceARN", "StorageVirtualMachinePeerId", "FileSystemId", "StorageVirtualMachineId"])
            .tags("Tags"),
        "DescribeDataRepositoryAssociations" => listed("Associations", karn("ResourceARN"),
            next_token(), &["ResourceARN", "AssociationId", "FileSystemId", "FileCacheId"])
            .tags("Tags"),
        "DescribeFileCaches" => listed("FileCaches", karn("ResourceARN"), next_token(),
            &["ResourceARN", "OwnerId", "FileCacheId", "FileCacheType", "FileCacheTypeVersion", "VpcId", "DNSName", "KmsKeyId"]),
        "DescribeFileSystems" => listed("FileSystems", karn("ResourceARN"), next_token(),
            &["ResourceARN", "OwnerId", "FileSystemId", "FileSystemType", "StorageType", "VpcId", "DNSName", "KmsKeyId", "FileSystemTypeVersion", "NetworkType"])
            .tags("Tags"),
        "DescribeS3AccessPointAttachments" => listed("S3AccessPointAttachments", kkey(&["Name"]),
            next_token(), &["Name", "Type"]),
        "DescribeSnapshots" => listed("Snapshots", karn("ResourceARN"), next_token(),
            &["ResourceARN", "SnapshotId", "Name", "VolumeId"]).tags("Tags"),
        "DescribeStorageVirtualMachines" => listed("StorageVirtualMachines", karn("ResourceARN"),
            next_token(),
            &["ResourceARN", "FileSystemId", "Name", "StorageVirtualMachineId", "Subtype", "UUID"])
            .tags("Tags"),
        "DescribeVolumes" => listed("Volumes", karn("ResourceARN"), next_token(),
            &["ResourceARN", "FileSystemId", "Name", "VolumeId", "VolumeType"]).tags("Tags"),
        "DescribeDataRepositoryTasks" => listed("DataRepositoryTasks", karn("ResourceARN"),
            next_token(),
            &["ResourceARN", "TaskId", "FileSystemId", "FileCacheId", "Lifecycle", "Type"]).tags("Tags"),
    }?;
    defer {
        CreateBackup => Review::Summary("Creates a backup of an existing Amazon FSx for Windows File Server file system, Amazon FSx for Lustre file system, Amazon FSx for NetApp ONTAP volume, or Amazon FSx for OpenZFS file system."),
        DescribeSharedVpcConfiguration => Review::Summary("Indicates whether participant accounts in your organization can create Amazon FSx for NetApp ONTAP Multi-AZ file systems in subnets that are shared by a virtual private cloud (VPC) owner."),
        UpdateSharedVpcConfiguration => Review::Summary("Configures whether participant accounts in your organization can create Amazon FSx for NetApp ONTAP Multi-AZ file systems in subnets that are shared by a virtual private cloud (VPC) owner."),
    }
    model: MODEL_DEFERRALS;
}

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
