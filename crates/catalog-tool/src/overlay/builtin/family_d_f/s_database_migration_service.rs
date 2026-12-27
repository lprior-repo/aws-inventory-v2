use super::support::{entries, karn, kkey, op, reviewed_with_model_deferrals, tok2};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "database-migration-service",
        entries(&[
            op(
                "DescribeDataProviders",
                "DataProviders",
                karn("DataProviderArn"),
                tok2("Marker", "Marker"),
            )
            .query(&["DataProviderArn", "DataProviderName", "Engine"]),
            op(
                "DescribeEventSubscriptions",
                "EventSubscriptionsList",
                kkey(&["CustSubscriptionId"]),
                tok2("Marker", "Marker"),
            )
            .query(&[
                "CustSubscriptionId",
                "CustomerAwsId",
                "Status",
                "SourceType",
            ]),
            op(
                "DescribeInstanceProfiles",
                "InstanceProfiles",
                karn("InstanceProfileArn"),
                tok2("Marker", "Marker"),
            )
            .query(&["InstanceProfileArn", "NetworkType", "InstanceProfileName"]),
            op(
                "DescribeMigrationProjects",
                "MigrationProjects",
                karn("MigrationProjectArn"),
                tok2("Marker", "Marker"),
            )
            .query(&[
                "MigrationProjectArn",
                "InstanceProfileArn",
                "MigrationProjectName",
                "InstanceProfileName",
            ]),
            op(
                "DescribeReplicationSubnetGroups",
                "ReplicationSubnetGroups",
                kkey(&["ReplicationSubnetGroupIdentifier"]),
                tok2("Marker", "Marker"),
            )
            .query(&[
                "ReplicationSubnetGroupIdentifier",
                "VpcId",
                "SubnetGroupStatus",
            ]),
            op(
                "DescribeReplications",
                "Replications",
                karn("ReplicationConfigArn"),
                tok2("Marker", "Marker"),
            )
            .query(&[
                "ReplicationConfigArn",
                "ReplicationConfigIdentifier",
                "ReplicationType",
                "Status",
            ]),
            op(
                "DescribeConnections",
                "Connections",
                kkey(&["ReplicationInstanceArn", "EndpointArn"]),
                tok2("Marker", "Marker"),
            )
            .query(&["ReplicationInstanceArn", "EndpointArn", "Status"]),
            op(
                "DescribeReplicationTaskAssessmentRuns",
                "ReplicationTaskAssessmentRuns",
                karn("ReplicationTaskAssessmentRunArn"),
                tok2("Marker", "Marker"),
            )
            .query(&[
                "ReplicationTaskAssessmentRunArn",
                "ReplicationTaskArn",
                "Status",
            ]),
            op(
                "DescribeReplicationTaskIndividualAssessments",
                "ReplicationTaskIndividualAssessments",
                karn("ReplicationTaskIndividualAssessmentArn"),
                tok2("Marker", "Marker"),
            )
            .query(&[
                "ReplicationTaskIndividualAssessmentArn",
                "ReplicationTaskAssessmentRunArn",
                "Status",
            ]),
            op(
                "DescribeDataMigrations",
                "DataMigrations",
                karn("DataMigrationArn"),
                tok2("Marker", "Marker"),
            )
            .no_settings()
            .query(&[
                "DataMigrationArn",
                "DataMigrationName",
                "DataMigrationStatus",
                "MigrationProjectArn",
            ]),
            op(
                "DescribePendingMaintenanceActions",
                "PendingMaintenanceActions",
                kkey(&["ResourceIdentifier"]),
                tok2("Marker", "Marker"),
            )
            .query(&["ResourceIdentifier"]),
        ])?,
        &[
            super::s_database_migration_service_decisions_0::ENTRIES,
            super::s_database_migration_service_decisions_1::ENTRIES,
            super::s_database_migration_service_decisions_2::ENTRIES,
            super::s_database_migration_service_decisions_3::ENTRIES,
        ],
        &[
            ("DescribeReplicationInstances", DenyReason::Content),
            ("DescribeCertificates", DenyReason::Secret),
            ("DescribeEndpoints", DenyReason::Secret),
            ("DescribeReplicationTasks", DenyReason::Content),
            ("DescribeReplicationConfigs", DenyReason::Content),
        ],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AddTagsToResource",
    "ApplyPendingMaintenanceAction",
    "CancelMetadataModelConversion",
    "CancelMetadataModelCreation",
    "CancelReplicationTaskAssessmentRun",
    "CreateDataMigration",
    "CreateDataProvider",
    "CreateEndpoint",
    "CreateEventSubscription",
    "CreateFleetAdvisorCollector",
    "CreateMigrationProject",
    "CreateReplicationConfig",
    "CreateReplicationInstance",
    "CreateReplicationSubnetGroup",
    "CreateReplicationTask",
    "DeleteCertificate",
    "DeleteConnection",
    "DeleteDataMigration",
    "DeleteDataProvider",
    "DeleteEndpoint",
    "DeleteEventSubscription",
    "DeleteFleetAdvisorCollector",
    "DeleteFleetAdvisorDatabases",
    "DeleteInstanceProfile",
    "DeleteMigrationProject",
    "DeleteReplicationConfig",
    "DeleteReplicationInstance",
    "DeleteReplicationSubnetGroup",
    "DeleteReplicationTask",
    "DeleteReplicationTaskAssessmentRun",
    "DescribeConversionConfiguration",
    "DescribeEndpointSettings",
    "DescribeMetadataModel",
    "DescribeMetadataModelChildren",
    "DescribeRefreshSchemasStatus",
    "DescribeReplicationInstanceTaskLogs",
    "DescribeReplicationTableStatistics",
    "DescribeSchemas",
    "DescribeTableStatistics",
    "ExportMetadataModelAssessment",
    "GetTargetSelectionRules",
    "ImportCertificate",
    "ModifyConversionConfiguration",
    "ModifyDataMigration",
    "ModifyDataProvider",
    "ModifyEndpoint",
    "ModifyEventSubscription",
    "ModifyInstanceProfile",
    "ModifyMigrationProject",
    "ModifyReplicationConfig",
    "ModifyReplicationInstance",
    "ModifyReplicationSubnetGroup",
    "ModifyReplicationTask",
    "MoveReplicationTask",
    "RebootReplicationInstance",
    "RefreshSchemas",
    "ReloadReplicationTables",
    "ReloadTables",
    "RemoveTagsFromResource",
    "StartDataMigration",
    "StartExtensionPackAssociation",
    "StartMetadataModelAssessment",
    "StartMetadataModelConversion",
    "StartMetadataModelCreation",
    "StartMetadataModelExportAsScript",
    "StartMetadataModelExportToTarget",
    "StartMetadataModelImport",
    "StartRecommendations",
    "StartReplication",
    "StartReplicationTask",
    "StartReplicationTaskAssessment",
    "StartReplicationTaskAssessmentRun",
    "StopDataMigration",
    "StopReplication",
    "StopReplicationTask",
    "TestConnection",
];
