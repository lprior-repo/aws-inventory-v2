use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "data-pipeline" => {
        "ListPipelines" => "AWS::DataPipeline::Pipeline",
    },
    "database-migration-service" => {
        "DescribeEventSubscriptions" => "AWS::DMS::EventSubscription",
        "DescribeEndpoints" => "AWS::DMS::Endpoint",
        "DescribeInstanceProfiles" => "AWS::DMS::InstanceProfile",
        "DescribeMigrationProjects" => "AWS::DMS::MigrationProject",
        "DescribeReplicationInstances" => "AWS::DMS::ReplicationInstance",
        "DescribeReplicationSubnetGroups" => "AWS::DMS::ReplicationSubnetGroup",
    },
    "databrew" => {
        "ListJobs" => "AWS::DataBrew::Job",
        "ListProjects" => "AWS::DataBrew::Project",
        "ListRulesets" => "AWS::DataBrew::Ruleset",
        "ListSchedules" => "AWS::DataBrew::Schedule",
    },
    "dataexchange" => {
        "ListDataGrants" => "AWS::ApiOnly::DataExchangeDataGrant",
        "ListDataSets" => "AWS::ApiOnly::DataExchangeDataSet",
        "ListReceivedDataGrants" => "AWS::ApiOnly::DataExchangeReceivedDataGrant",
    },
    "datasync" => {
        "ListAgents" => "AWS::DataSync::Agent",
        "ListLocations" => "AWS::ApiOnly::DataSyncLocation",
        "ListTasks" => "AWS::DataSync::Task",
        "ListTaskExecutions" => "AWS::ApiOnly::DataSyncTaskExecution",
    },
];
