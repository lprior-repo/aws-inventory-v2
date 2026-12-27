use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{ApiOnlyMapping, OperationMapping};

pub(super) const API_ONLY: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::DMSReplication" => "Provisioned DMS serverless execution status keyed by configuration ARN is distinct from replication configuration, mappings and settings and has no pinned CFN type.",
    "AWS::ApiOnly::DMSConnection" => "Existing endpoint and replication-instance connection-test status is not an endpoint definition or secret-bearing connection payload; no pinned CFN type.",
    "AWS::ApiOnly::DMSAssessmentRun" => "Replication-task assessment-run control summary is distinct from assessment report contents and has no pinned CFN type.",
    "AWS::ApiOnly::DMSIndividualAssessment" => "Individual replication-task assessment status is distinct from assessment report contents and has no pinned CFN type.",
    "AWS::ApiOnly::DMSCollector" => "Fleet Advisor collector status metadata is not a collector configuration object and has no pinned CFN type.",
    "AWS::ApiOnly::DMSScannedDatabase" => "Fleet Advisor scanned-database discovery summary is not a database resource and has no pinned CFN type.",
    "AWS::ApiOnly::DMSPendingMaintenanceAction" => "Pending maintenance action status is not a configuration object and has no pinned CFN type.",
    "AWS::ApiOnly::DMSDataMigration" => "Historical migration project summary (WithoutSettings=true) is not a project definition and has no pinned CFN type.",
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "database-migration-service" => {
        "DescribeDataProviders" => "AWS::DMS::DataProvider",
        "DescribeDataMigrations" => "AWS::ApiOnly::DMSDataMigration",
        "DescribeReplications" => "AWS::ApiOnly::DMSReplication",
        "DescribeConnections" => "AWS::ApiOnly::DMSConnection",
        "DescribeReplicationTaskAssessmentRuns" => "AWS::ApiOnly::DMSAssessmentRun",
        "DescribeReplicationTaskIndividualAssessments" => "AWS::ApiOnly::DMSIndividualAssessment",
        "DescribeFleetAdvisorCollectors" => "AWS::ApiOnly::DMSCollector",
        "DescribeFleetAdvisorDatabases" => "AWS::ApiOnly::DMSScannedDatabase",
        "DescribePendingMaintenanceActions" => "AWS::ApiOnly::DMSPendingMaintenanceAction",
    },
];
