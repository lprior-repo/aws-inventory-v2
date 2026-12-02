use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "mgn" => {
        "DescribeSourceServers" => "AWS::ApiOnly::MigrationSourceServer",
        "DescribeReplicationConfigurationTemplates" => "AWS::MGN::ReplicationConfigurationTemplate",
        "DescribeLaunchConfigurationTemplates" => "AWS::MGN::LaunchConfigurationTemplate",
        "DescribeVcenterClients" => "AWS::ApiOnly::MigrationVcenterClient",
        "ListApplications" => "AWS::MGN::Application",
        "ListConnectors" => "AWS::MGN::Connector",
        "ListWaves" => "AWS::MGN::Wave",
    },
    "migration-hub-refactor-spaces" => {
        "ListEnvironments" => "AWS::RefactorSpaces::Environment",
        "ListApplications" => "AWS::RefactorSpaces::Application",
        "ListServices" => "AWS::RefactorSpaces::Service",
    },
    "migration-hub" => {
        "ListProgressUpdateStreams" => "AWS::ApiOnly::MigrationProgressUpdateStream",
        "ListApplicationStates" => "AWS::ApiOnly::MigrationApplicationState",
    },
    "migrationhub-config" => {
        "DescribeHomeRegionControls" => "AWS::ApiOnly::MigrationHomeRegionControl",
    },
    "migrationhuborchestrator" => {
        "ListWorkflows" => "AWS::ApiOnly::MigrationOrchestratorWorkflow",
    },
    "migrationhubstrategy" => {
        "ListCollectors" => "AWS::ApiOnly::MigrationStrategyCollector",
        "ListAnalyzableServers" => "AWS::ApiOnly::MigrationStrategyAnalyzableServer",
        "ListApplicationComponents" => "AWS::ApiOnly::MigrationStrategyApplicationComponent",
        "ListImportFileTask" => "AWS::ApiOnly::MigrationStrategyImportFileTask",
        "ListServers" => "AWS::ApiOnly::MigrationStrategyServer",
    },
    "mpa" => {
        "ListApprovalTeams" => "AWS::MPA::ApprovalTeam",
        "ListIdentitySources" => "AWS::MPA::IdentitySource",
    },
    "mq" => {
        "ListBrokers" => "AWS::AmazonMQ::Broker",
        "ListConfigurations" => "AWS::AmazonMQ::Configuration",
        "DescribeBroker" => "AWS::AmazonMQ::Broker",
    },
];
