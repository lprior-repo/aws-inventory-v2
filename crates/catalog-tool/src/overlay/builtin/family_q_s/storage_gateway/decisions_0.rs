use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AddCache",
                "AddTagsToResource",
                "AddUploadBuffer",
                "AddWorkingStorage",
                "AssociateFileSystem",
                "AttachVolume",
                "CancelArchival",
                "CancelCacheReport",
                "CancelRetrieval",
                "CreateCachediSCSIVolume",
                "CreateNFSFileShare",
                "CreateSMBFileShare",
                "CreateSnapshot",
                "CreateSnapshotFromVolumeRecoveryPoint",
                "CreateStorediSCSIVolume",
                "CreateTapePool",
                "CreateTapeWithBarcode",
                "CreateTapes",
                "DeleteAutomaticTapeCreationPolicy",
                "DeleteBandwidthRateLimit",
                "DeleteCacheReport",
                "DeleteFileShare",
                "DeleteGateway",
                "DeleteSnapshotSchedule",
                "DeleteTape",
                "DeleteTapeArchive",
                "DeleteTapePool",
                "DeleteVolume",
                "DetachVolume",
                "DisableGateway",
                "DisassociateFileSystem",
                "EvictFilesFailingUpload",
            ],
        ),
        (
            DenyReason::Secret,
            &["DeleteChapCredentials", "DescribeChapCredentials"],
        ),
    ],
};
