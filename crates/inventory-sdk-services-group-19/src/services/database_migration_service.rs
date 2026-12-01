use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "database_migration_service/op_describe_connections.rs"]
mod op_describe_connections;
#[path = "database_migration_service/op_describe_data_migrations.rs"]
mod op_describe_data_migrations;
#[path = "database_migration_service/op_describe_data_providers.rs"]
mod op_describe_data_providers;
#[path = "database_migration_service/op_describe_event_subscriptions.rs"]
mod op_describe_event_subscriptions;
#[path = "database_migration_service/op_describe_fleet_advisor_collectors.rs"]
mod op_describe_fleet_advisor_collectors;
#[path = "database_migration_service/op_describe_fleet_advisor_databases.rs"]
mod op_describe_fleet_advisor_databases;
#[path = "database_migration_service/op_describe_instance_profiles.rs"]
mod op_describe_instance_profiles;
#[path = "database_migration_service/op_describe_migration_projects.rs"]
mod op_describe_migration_projects;
#[path = "database_migration_service/op_describe_pending_maintenance_actions.rs"]
mod op_describe_pending_maintenance_actions;
#[path = "database_migration_service/op_describe_replication_subnet_groups.rs"]
mod op_describe_replication_subnet_groups;
#[path = "database_migration_service/op_describe_replication_task_assessment_runs.rs"]
mod op_describe_replication_task_assessment_runs;
#[path = "database_migration_service/op_describe_replication_task_individual_assessments.rs"]
mod op_describe_replication_task_individual_assessments;
#[path = "database_migration_service/op_describe_replications.rs"]
mod op_describe_replications;

fn client(context: &Context) -> Result<aws_sdk_databasemigration::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_databasemigration::Client>("aws_sdk_databasemigration", context.max_body_bytes(), || {
        let config = aws_sdk_databasemigration::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_databasemigration::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeConnections" | "describe_connections" => true,
        "DescribeDataMigrations" | "describe_data_migrations" => true,
        "DescribeDataProviders" | "describe_data_providers" => true,
        "DescribeEventSubscriptions" | "describe_event_subscriptions" => true,
        "DescribeFleetAdvisorCollectors" | "describe_fleet_advisor_collectors" => true,
        "DescribeFleetAdvisorDatabases" | "describe_fleet_advisor_databases" => true,
        "DescribeInstanceProfiles" | "describe_instance_profiles" => true,
        "DescribeMigrationProjects" | "describe_migration_projects" => true,
        "DescribePendingMaintenanceActions" | "describe_pending_maintenance_actions" => true,
        "DescribeReplicationSubnetGroups" | "describe_replication_subnet_groups" => true,
        "DescribeReplicationTaskAssessmentRuns" | "describe_replication_task_assessment_runs" => true,
        "DescribeReplicationTaskIndividualAssessments" | "describe_replication_task_individual_assessments" => true,
        "DescribeReplications" | "describe_replications" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeConnections" | "describe_connections" => op_describe_connections::invoke(context, input).await,
        "DescribeDataMigrations" | "describe_data_migrations" => op_describe_data_migrations::invoke(context, input).await,
        "DescribeDataProviders" | "describe_data_providers" => op_describe_data_providers::invoke(context, input).await,
        "DescribeEventSubscriptions" | "describe_event_subscriptions" => op_describe_event_subscriptions::invoke(context, input).await,
        "DescribeFleetAdvisorCollectors" | "describe_fleet_advisor_collectors" => op_describe_fleet_advisor_collectors::invoke(context, input).await,
        "DescribeFleetAdvisorDatabases" | "describe_fleet_advisor_databases" => op_describe_fleet_advisor_databases::invoke(context, input).await,
        "DescribeInstanceProfiles" | "describe_instance_profiles" => op_describe_instance_profiles::invoke(context, input).await,
        "DescribeMigrationProjects" | "describe_migration_projects" => op_describe_migration_projects::invoke(context, input).await,
        "DescribePendingMaintenanceActions" | "describe_pending_maintenance_actions" => op_describe_pending_maintenance_actions::invoke(context, input).await,
        "DescribeReplicationSubnetGroups" | "describe_replication_subnet_groups" => op_describe_replication_subnet_groups::invoke(context, input).await,
        "DescribeReplicationTaskAssessmentRuns" | "describe_replication_task_assessment_runs" => op_describe_replication_task_assessment_runs::invoke(context, input).await,
        "DescribeReplicationTaskIndividualAssessments" | "describe_replication_task_individual_assessments" => op_describe_replication_task_individual_assessments::invoke(context, input).await,
        "DescribeReplications" | "describe_replications" => op_describe_replications::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "database-migration-service"))),
    }
}
