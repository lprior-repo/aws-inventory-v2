use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetSnapshot",
            "Requires one of snapshotName or snapshotArn; neither is marked required in the pinned structure. ListSnapshots provides the complete root; no single required-selector binding is asserted here.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags assigned to a resource.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "CreateCustomDomainAssociation",
                "CreateEndpointAccess",
                "CreateNamespace",
                "CreateReservation",
                "CreateScheduledAction",
                "CreateSnapshot",
                "CreateSnapshotCopyConfiguration",
                "CreateUsageLimit",
                "CreateWorkgroup",
                "DeleteCustomDomainAssociation",
                "DeleteEndpointAccess",
                "DeleteNamespace",
                "DeleteResourcePolicy",
                "DeleteScheduledAction",
                "DeleteSnapshot",
                "DeleteSnapshotCopyConfiguration",
                "DeleteUsageLimit",
                "DeleteWorkgroup",
                "PutResourcePolicy",
                "RestoreFromRecoveryPoint",
                "RestoreFromSnapshot",
                "RestoreTableFromRecoveryPoint",
                "RestoreTableFromSnapshot",
                "TagResource",
                "UntagResource",
                "UpdateCustomDomainAssociation",
                "UpdateEndpointAccess",
                "UpdateLakehouseConfiguration",
                "UpdateNamespace",
                "UpdateScheduledAction",
                "UpdateSnapshot",
                "UpdateSnapshotCopyConfiguration",
                "UpdateUsageLimit",
                "UpdateWorkgroup",
            ],
        ),
        (DenyReason::Secret, &["GetCredentials"]),
        (
            DenyReason::ReferenceData,
            &["ListReservationOfferings", "ListTracks"],
        ),
    ],
};
