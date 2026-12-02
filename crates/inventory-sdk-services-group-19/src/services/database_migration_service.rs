use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeConnections" | "describe_connections" | "DescribeDataMigrations" | "describe_data_migrations" | "DescribeDataProviders" | "describe_data_providers" | "DescribeEventSubscriptions" | "describe_event_subscriptions" | "DescribeFleetAdvisorCollectors" | "describe_fleet_advisor_collectors" | "DescribeFleetAdvisorDatabases" | "describe_fleet_advisor_databases" | "DescribeInstanceProfiles" | "describe_instance_profiles" | "DescribeMigrationProjects" | "describe_migration_projects" | "DescribePendingMaintenanceActions" | "describe_pending_maintenance_actions" | "DescribeReplicationSubnetGroups" | "describe_replication_subnet_groups" | "DescribeReplicationTaskAssessmentRuns" | "describe_replication_task_assessment_runs" | "DescribeReplicationTaskIndividualAssessments" | "describe_replication_task_individual_assessments" | "DescribeReplications" | "describe_replications")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeConnections" | "describe_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_connections::invoke(context, input)); future.await }
        "DescribeDataMigrations" | "describe_data_migrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_data_migrations::invoke(context, input)); future.await }
        "DescribeDataProviders" | "describe_data_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_data_providers::invoke(context, input)); future.await }
        "DescribeEventSubscriptions" | "describe_event_subscriptions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_event_subscriptions::invoke(context, input)); future.await }
        "DescribeFleetAdvisorCollectors" | "describe_fleet_advisor_collectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_fleet_advisor_collectors::invoke(context, input)); future.await }
        "DescribeFleetAdvisorDatabases" | "describe_fleet_advisor_databases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_fleet_advisor_databases::invoke(context, input)); future.await }
        "DescribeInstanceProfiles" | "describe_instance_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_instance_profiles::invoke(context, input)); future.await }
        "DescribeMigrationProjects" | "describe_migration_projects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_migration_projects::invoke(context, input)); future.await }
        "DescribePendingMaintenanceActions" | "describe_pending_maintenance_actions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_pending_maintenance_actions::invoke(context, input)); future.await }
        "DescribeReplicationSubnetGroups" | "describe_replication_subnet_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_replication_subnet_groups::invoke(context, input)); future.await }
        "DescribeReplicationTaskAssessmentRuns" | "describe_replication_task_assessment_runs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_replication_task_assessment_runs::invoke(context, input)); future.await }
        "DescribeReplicationTaskIndividualAssessments" | "describe_replication_task_individual_assessments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_replication_task_individual_assessments::invoke(context, input)); future.await }
        "DescribeReplications" | "describe_replications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_replications::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "database-migration-service"))),
    }
}
