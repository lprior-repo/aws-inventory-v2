use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ConvertRecoveryPointToSnapshot",
            "Required selectors recoveryPointId, snapshotName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members snapshot. Pinned purpose: Converts a recovery point to a snapshot. For more information about recovery points and snapshots, see Working with snapshots and recovery points .",
        ),
        (
            "GetCustomDomainAssociation",
            "Required selectors customDomainName, workgroupName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members customDomainName, workgroupName, customDomainCertificateArn, customDomainCertificateExpiryTime. Pinned purpose: Gets information about a specific custom domain association.",
        ),
        (
            "GetEndpointAccess",
            "Required selectors endpointName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members endpoint. Pinned purpose: Returns information, such as the name, about a VPC endpoint.",
        ),
        (
            "GetIdentityCenterAuthToken",
            "Required selectors workgroupNames are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members token, expirationTime. Pinned purpose: Returns an Identity Center authentication token for accessing Amazon Redshift Serverless workgroups. The token provides secure access to data within the specified workgroups using Identity Center identity propagation. The token expires after a specif",
        ),
        (
            "GetNamespace",
            "Required selectors namespaceName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members namespace. Pinned purpose: Returns information about a namespace in Amazon Redshift Serverless.",
        ),
        (
            "GetRecoveryPoint",
            "Required selectors recoveryPointId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members recoveryPoint. Pinned purpose: Returns information about a recovery point.",
        ),
        (
            "GetReservation",
            "Required selectors reservationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members reservation. Pinned purpose: Gets an Amazon Redshift Serverless reservation. A reservation gives you the option to commit to a specified number of Redshift Processing Units (RPUs) for a year at a discount from Serverless on-demand (OD) rates.",
        ),
        (
            "GetReservationOffering",
            "Required selectors offeringId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members reservationOffering. Pinned purpose: Returns the reservation offering. The offering determines the payment schedule for the reservation.",
        ),
        (
            "GetResourcePolicy",
            "Required selectors resourceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members resourcePolicy. Pinned purpose: Returns a resource policy.",
        ),
        (
            "GetScheduledAction",
            "Required selectors scheduledActionName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members scheduledAction. Pinned purpose: Returns information about a scheduled action.",
        ),
        (
            "GetSnapshot",
            "Requires one of snapshotName or snapshotArn; neither is marked required in the pinned structure. ListSnapshots provides the complete root; no single required-selector binding is asserted here.",
        ),
        (
            "GetTableRestoreStatus",
            "Required selectors tableRestoreRequestId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members tableRestoreStatus. Pinned purpose: Returns information about a TableRestoreStatus object.",
        ),
        (
            "GetTrack",
            "Required selectors trackName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members track. Pinned purpose: Get the Redshift Serverless version for a specified track.",
        ),
        (
            "GetUsageLimit",
            "Required selectors usageLimitId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members usageLimit. Pinned purpose: Returns information about a usage limit.",
        ),
        (
            "GetWorkgroup",
            "Required selectors workgroupName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members workgroup. Pinned purpose: Returns information about a specific workgroup.",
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
