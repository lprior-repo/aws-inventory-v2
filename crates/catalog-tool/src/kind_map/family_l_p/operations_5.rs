use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "mgn",
        "DescribeSourceServers",
        "AWS::ApiOnly::MigrationSourceServer",
    ),
    operation(
        "mgn",
        "DescribeReplicationConfigurationTemplates",
        "AWS::MGN::ReplicationConfigurationTemplate",
    ),
    operation(
        "mgn",
        "DescribeLaunchConfigurationTemplates",
        "AWS::MGN::LaunchConfigurationTemplate",
    ),
    operation(
        "mgn",
        "DescribeVcenterClients",
        "AWS::ApiOnly::MigrationVcenterClient",
    ),
    operation("mgn", "ListApplications", "AWS::MGN::Application"),
    operation("mgn", "ListConnectors", "AWS::MGN::Connector"),
    operation("mgn", "ListWaves", "AWS::MGN::Wave"),
    operation(
        "migration-hub-refactor-spaces",
        "ListEnvironments",
        "AWS::RefactorSpaces::Environment",
    ),
    operation(
        "migration-hub-refactor-spaces",
        "ListApplications",
        "AWS::RefactorSpaces::Application",
    ),
    operation(
        "migration-hub-refactor-spaces",
        "ListServices",
        "AWS::RefactorSpaces::Service",
    ),
    operation(
        "migration-hub",
        "ListProgressUpdateStreams",
        "AWS::ApiOnly::MigrationProgressUpdateStream",
    ),
    operation(
        "migration-hub",
        "ListApplicationStates",
        "AWS::ApiOnly::MigrationApplicationState",
    ),
    operation(
        "migrationhub-config",
        "DescribeHomeRegionControls",
        "AWS::ApiOnly::MigrationHomeRegionControl",
    ),
    operation(
        "migrationhuborchestrator",
        "ListWorkflows",
        "AWS::ApiOnly::MigrationOrchestratorWorkflow",
    ),
    operation(
        "migrationhubstrategy",
        "ListCollectors",
        "AWS::ApiOnly::MigrationStrategyCollector",
    ),
    operation(
        "migrationhubstrategy",
        "ListAnalyzableServers",
        "AWS::ApiOnly::MigrationStrategyAnalyzableServer",
    ),
    operation(
        "migrationhubstrategy",
        "ListApplicationComponents",
        "AWS::ApiOnly::MigrationStrategyApplicationComponent",
    ),
    operation(
        "migrationhubstrategy",
        "ListImportFileTask",
        "AWS::ApiOnly::MigrationStrategyImportFileTask",
    ),
    operation(
        "migrationhubstrategy",
        "ListServers",
        "AWS::ApiOnly::MigrationStrategyServer",
    ),
    operation("mpa", "ListApprovalTeams", "AWS::MPA::ApprovalTeam"),
    operation("mpa", "ListIdentitySources", "AWS::MPA::IdentitySource"),
    operation("mq", "ListBrokers", "AWS::AmazonMQ::Broker"),
    operation("mq", "ListConfigurations", "AWS::AmazonMQ::Configuration"),
    operation("mq", "DescribeBroker", "AWS::AmazonMQ::Broker"),
];
