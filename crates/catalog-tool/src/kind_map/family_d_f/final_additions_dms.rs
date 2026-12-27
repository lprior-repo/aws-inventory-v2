use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{ApiOnlyMapping, OperationMapping};

pub(super) const API_ONLY: &[ApiOnlyMapping<'static>] = api_only_rows![
    DMSReplication => "Provisioned DMS serverless execution status keyed by configuration ARN is distinct from replication configuration, mappings and settings and has no pinned CFN type.",
    DMSConnection => "Existing endpoint and replication-instance connection-test status is not an endpoint definition or secret-bearing connection payload; no pinned CFN type.",
    DMSAssessmentRun => "Replication-task assessment-run control summary is distinct from assessment report contents and has no pinned CFN type.",
    DMSIndividualAssessment => "Individual replication-task assessment status is distinct from assessment report contents and has no pinned CFN type.",
    DMSCollector => "Fleet Advisor collector status metadata is not a collector configuration object and has no pinned CFN type.",
    DMSScannedDatabase => "Fleet Advisor scanned-database discovery summary is not a database resource and has no pinned CFN type.",
    DMSPendingMaintenanceAction => "Pending maintenance action status is not a configuration object and has no pinned CFN type.",
    DMSDataMigration => "Historical migration project summary (WithoutSettings=true) is not a project definition and has no pinned CFN type.",
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "database-migration-service" => {
        DMS::DataProvider => [DescribeDataProviders],
        ApiOnly::DMSDataMigration => [DescribeDataMigrations],
        ApiOnly::DMSReplication => [DescribeReplications],
        ApiOnly::DMSConnection => [DescribeConnections],
        ApiOnly::DMSAssessmentRun => [DescribeReplicationTaskAssessmentRuns],
        ApiOnly::DMSIndividualAssessment => [DescribeReplicationTaskIndividualAssessments],
        ApiOnly::DMSCollector => [DescribeFleetAdvisorCollectors],
        ApiOnly::DMSScannedDatabase => [DescribeFleetAdvisorDatabases],
        ApiOnly::DMSPendingMaintenanceAction => [DescribePendingMaintenanceActions],
    },
];
