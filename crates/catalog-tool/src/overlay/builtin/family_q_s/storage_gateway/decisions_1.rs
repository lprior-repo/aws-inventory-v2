use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "ListTagsForResource",
        "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceARN. Pinned purpose: Lists the tags that have been added to the specified resource. This operation is supported in storage gateways of all types.",
    )],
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
