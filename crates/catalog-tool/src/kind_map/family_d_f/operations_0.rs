use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "data-pipeline",
        "ListPipelines",
        "AWS::DataPipeline::Pipeline",
    ),
    operation(
        "database-migration-service",
        "DescribeEventSubscriptions",
        "AWS::DMS::EventSubscription",
    ),
    operation(
        "database-migration-service",
        "DescribeEndpoints",
        "AWS::DMS::Endpoint",
    ),
    operation(
        "database-migration-service",
        "DescribeInstanceProfiles",
        "AWS::DMS::InstanceProfile",
    ),
    operation(
        "database-migration-service",
        "DescribeMigrationProjects",
        "AWS::DMS::MigrationProject",
    ),
    operation(
        "database-migration-service",
        "DescribeReplicationInstances",
        "AWS::DMS::ReplicationInstance",
    ),
    operation(
        "database-migration-service",
        "DescribeReplicationSubnetGroups",
        "AWS::DMS::ReplicationSubnetGroup",
    ),
    operation("databrew", "ListJobs", "AWS::DataBrew::Job"),
    operation("databrew", "ListProjects", "AWS::DataBrew::Project"),
    operation("databrew", "ListRulesets", "AWS::DataBrew::Ruleset"),
    operation("databrew", "ListSchedules", "AWS::DataBrew::Schedule"),
    operation(
        "dataexchange",
        "ListDataGrants",
        "AWS::ApiOnly::DataExchangeDataGrant",
    ),
    operation(
        "dataexchange",
        "ListDataSets",
        "AWS::ApiOnly::DataExchangeDataSet",
    ),
    operation(
        "dataexchange",
        "ListReceivedDataGrants",
        "AWS::ApiOnly::DataExchangeReceivedDataGrant",
    ),
    operation("datasync", "ListAgents", "AWS::DataSync::Agent"),
    operation(
        "datasync",
        "ListLocations",
        "AWS::ApiOnly::DataSyncLocation",
    ),
    operation("datasync", "ListTasks", "AWS::DataSync::Task"),
    operation(
        "datasync",
        "ListTaskExecutions",
        "AWS::ApiOnly::DataSyncTaskExecution",
    ),
];
