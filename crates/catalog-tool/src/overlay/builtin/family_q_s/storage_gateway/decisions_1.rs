use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListLocalDisks",
            "Required selectors GatewayARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members GatewayARN, Disks. Pinned purpose: Returns a list of the gateway's local disks. To specify which gateway to describe, you use the Amazon Resource Name (ARN) of the gateway in the body of the request. The request returns a list of all disks, specifying which are configured as working s",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceARN. Pinned purpose: Lists the tags that have been added to the specified resource. This operation is supported in storage gateways of all types.",
        ),
        (
            "ListVolumeInitiators",
            "Required selectors VolumeARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Initiators. Pinned purpose: Lists iSCSI initiators that are connected to a volume. You can use this operation to determine whether a volume is being used or not. This operation is only supported in the cached volume and stored volume gateway types.",
        ),
        (
            "ListVolumeRecoveryPoints",
            "Required selectors GatewayARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members GatewayARN, VolumeRecoveryPointInfos. Pinned purpose: Lists the recovery points for a specified gateway. This operation is only supported in the cached volume gateway type. Each cache volume has one recovery point. A volume recovery point is a point in time at which all data of the volume is consistent ",
        ),
        (
            "RefreshCache",
            "Required selectors FileShareARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members FileShareARN, NotificationId. Pinned purpose: Refreshes the cached inventory of objects for the specified file share. This operation finds objects in the Amazon S3 bucket that were added, removed, or replaced since the gateway last listed the bucket's contents and cached the results. This operat",
        ),
        (
            "ShutdownGateway",
            "Required selectors GatewayARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members GatewayARN. Pinned purpose: Shuts down a Tape Gateway or Volume Gateway. To specify which gateway to shut down, use the Amazon Resource Name (ARN) of the gateway in the body of your request. This API action cannot be used to shut down S3 File Gateway or FSx File Gateway. The op",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "JoinDomain",
                "NotifyWhenUploaded",
                "RemoveTagsFromResource",
                "ResetCache",
                "SetLocalConsolePassword",
                "SetSMBGuestPassword",
                "StartAvailabilityMonitorTest",
                "StartCacheReport",
                "StartGateway",
                "UpdateAutomaticTapeCreationPolicy",
                "UpdateBandwidthRateLimit",
                "UpdateBandwidthRateLimitSchedule",
                "UpdateFileSystemAssociation",
                "UpdateGatewayInformation",
                "UpdateGatewaySoftwareNow",
                "UpdateMaintenanceStartTime",
                "UpdateNFSFileShare",
                "UpdateSMBFileShare",
                "UpdateSMBFileShareVisibility",
                "UpdateSMBLocalGroups",
                "UpdateSMBSecurityStrategy",
                "UpdateSnapshotSchedule",
                "UpdateVTLDeviceType",
            ],
        ),
        (
            DenyReason::Content,
            &["RetrieveTapeArchive", "RetrieveTapeRecoveryPoint"],
        ),
        (DenyReason::Secret, &["UpdateChapCredentials"]),
    ],
};
