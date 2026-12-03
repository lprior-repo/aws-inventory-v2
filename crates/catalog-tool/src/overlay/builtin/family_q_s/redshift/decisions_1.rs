use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeCustomDomainAssociations",
            "Outer Associations group certificate ARN/expiry with CertificateAssociations[] resources. Flat item selection cannot flatten the nested domain/cluster entries while retaining outer certificate context for exact resource identity.",
        ),
        (
            "DescribeDataShares",
            "Without ProducerArn or ConsumerArn selector, datashares can include foreign producers/consumer associations. DescribeDataSharesForProducer is the scoped producer-owned root; a generic copy would attribute foreign ARNs to this account.",
        ),
        (
            "DescribeDataSharesForConsumer",
            "Returns datashares owned by other producer accounts. Consumer access is an association, not ownership of the DataShareArn; requires an association identity and cross-account target relation rather than a local datashare resource.",
        ),
        (
            "DescribeEvents",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Marker, Events. Pinned request/ownership contract: Returns events related to clusters, security groups, snapshots, and parameter groups for the past 14 days. Events specific to a particular cluster, security group, snapshot or parameter group can be obtained by providing the name as a parameter. By default, the past hour of events are returned.",
        ),
        (
            "DescribeStorage",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members TotalBackupSizeInMegaBytes, TotalProvisionedStorageInMegaBytes. Pinned request/ownership contract: Returns account level backups storage size and provisional storage.",
        ),
    ],
    denied: &[
        (
            DenyReason::ReferenceData,
            &[
                "DescribeClusterTracks",
                "DescribeClusterVersions",
                "DescribeEventCategories",
                "DescribeOrderableClusterOptions",
                "DescribeReservedNodeOfferings",
            ],
        ),
        (
            DenyReason::Secret,
            &[
                "DescribeClusters",
                "DisableSnapshotCopy",
                "EnableSnapshotCopy",
                "FailoverPrimaryCompute",
                "GetClusterCredentials",
                "GetClusterCredentialsWithIAM",
                "ModifyCluster",
                "ModifyClusterDbRevision",
                "ModifyClusterIamRoles",
                "ModifyClusterMaintenance",
                "ModifySnapshotCopyRetentionPeriod",
                "PauseCluster",
                "RebootCluster",
            ],
        ),
        (
            DenyReason::Mutating,
            &[
                "DisableLogging",
                "DisassociateDataShareConsumer",
                "EnableLogging",
                "ModifyAquaConfiguration",
                "ModifyAuthenticationProfile",
                "ModifyClusterParameterGroup",
                "ModifyClusterSnapshot",
                "ModifyClusterSnapshotSchedule",
                "ModifyClusterSubnetGroup",
                "ModifyCustomDomainAssociation",
                "ModifyEndpointAccess",
                "ModifyEventSubscription",
                "ModifyIntegration",
                "ModifyLakehouseConfiguration",
                "ModifyQev2IdcApplication",
                "ModifyRedshiftIdcApplication",
                "ModifyScheduledAction",
                "ModifySnapshotSchedule",
                "ModifyUsageLimit",
                "PurchaseReservedNodeOffering",
                "PutResourcePolicy",
            ],
        ),
    ],
};
