service_decisions! {
    defer {}
    deny {
        Mutating => [
            AddCache, AddTagsToResource, AddUploadBuffer, AddWorkingStorage, AssociateFileSystem,
            AttachVolume, CancelArchival, CancelCacheReport, CancelRetrieval,
            CreateCachediSCSIVolume, CreateNFSFileShare, CreateSMBFileShare, CreateSnapshot,
            CreateSnapshotFromVolumeRecoveryPoint, CreateStorediSCSIVolume, CreateTapePool,
            CreateTapeWithBarcode, CreateTapes, DeleteAutomaticTapeCreationPolicy,
            DeleteBandwidthRateLimit, DeleteCacheReport, DeleteFileShare, DeleteGateway,
            DeleteSnapshotSchedule, DeleteTape, DeleteTapeArchive, DeleteTapePool, DeleteVolume,
            DetachVolume, DisableGateway, DisassociateFileSystem, EvictFilesFailingUpload,
        ],
        Secret => [DeleteChapCredentials, DescribeChapCredentials],
    }
}
