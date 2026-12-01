use crate::kind_map::source::operation;
use crate::kind_map::{ApiOnlyMapping, OperationMapping};

pub(super) const API_ONLY: &[ApiOnlyMapping<'static>] = &[
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DMSReplication",
        reason: "Provisioned DMS serverless execution status keyed by configuration ARN is distinct from replication configuration, mappings and settings and has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DMSConnection",
        reason: "Existing endpoint and replication-instance connection-test status is not an endpoint definition or secret-bearing connection payload; no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DMSAssessmentRun",
        reason: "Replication-task assessment-run control summary is distinct from assessment report contents and has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DMSIndividualAssessment",
        reason: "Individual replication-task assessment status is distinct from assessment report contents and has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DMSCollector",
        reason: "Fleet Advisor collector status metadata is not a collector configuration object and has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DMSScannedDatabase",
        reason: "Fleet Advisor scanned-database discovery summary is not a database resource and has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DMSPendingMaintenanceAction",
        reason: "Pending maintenance action status is not a configuration object and has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DMSDataMigration",
        reason: "Historical migration project summary (WithoutSettings=true) is not a project definition and has no pinned CFN type.",
    },
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = &[
    operation(
        "database-migration-service",
        "DescribeDataProviders",
        "AWS::DMS::DataProvider",
    ),
    operation(
        "database-migration-service",
        "DescribeDataMigrations",
        "AWS::ApiOnly::DMSDataMigration",
    ),
    operation(
        "database-migration-service",
        "DescribeReplications",
        "AWS::ApiOnly::DMSReplication",
    ),
    operation(
        "database-migration-service",
        "DescribeConnections",
        "AWS::ApiOnly::DMSConnection",
    ),
    operation(
        "database-migration-service",
        "DescribeReplicationTaskAssessmentRuns",
        "AWS::ApiOnly::DMSAssessmentRun",
    ),
    operation(
        "database-migration-service",
        "DescribeReplicationTaskIndividualAssessments",
        "AWS::ApiOnly::DMSIndividualAssessment",
    ),
    operation(
        "database-migration-service",
        "DescribeFleetAdvisorCollectors",
        "AWS::ApiOnly::DMSCollector",
    ),
    operation(
        "database-migration-service",
        "DescribeFleetAdvisorDatabases",
        "AWS::ApiOnly::DMSScannedDatabase",
    ),
    operation(
        "database-migration-service",
        "DescribePendingMaintenanceActions",
        "AWS::ApiOnly::DMSPendingMaintenanceAction",
    ),
];
