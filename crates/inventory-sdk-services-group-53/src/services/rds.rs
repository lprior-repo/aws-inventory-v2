use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "rds/op_describe_account_attributes.rs"]
mod op_describe_account_attributes;
#[path = "rds/op_describe_blue_green_deployments.rs"]
mod op_describe_blue_green_deployments;
#[path = "rds/op_describe_db_capacity_reservations.rs"]
mod op_describe_db_capacity_reservations;
#[path = "rds/op_describe_db_cluster_automated_backups.rs"]
mod op_describe_db_cluster_automated_backups;
#[path = "rds/op_describe_db_cluster_endpoints.rs"]
mod op_describe_db_cluster_endpoints;
#[path = "rds/op_describe_db_cluster_parameter_groups.rs"]
mod op_describe_db_cluster_parameter_groups;
#[path = "rds/op_describe_db_cluster_parameters.rs"]
mod op_describe_db_cluster_parameters;
#[path = "rds/op_describe_db_cluster_snapshots.rs"]
mod op_describe_db_cluster_snapshots;
#[path = "rds/op_describe_db_clusters.rs"]
mod op_describe_db_clusters;
#[path = "rds/op_describe_db_instance_automated_backups.rs"]
mod op_describe_db_instance_automated_backups;
#[path = "rds/op_describe_db_instances.rs"]
mod op_describe_db_instances;
#[path = "rds/op_describe_db_parameter_groups.rs"]
mod op_describe_db_parameter_groups;
#[path = "rds/op_describe_db_parameters.rs"]
mod op_describe_db_parameters;
#[path = "rds/op_describe_db_proxies.rs"]
mod op_describe_db_proxies;
#[path = "rds/op_describe_db_proxy_endpoints.rs"]
mod op_describe_db_proxy_endpoints;
#[path = "rds/op_describe_db_security_groups.rs"]
mod op_describe_db_security_groups;
#[path = "rds/op_describe_db_shard_groups.rs"]
mod op_describe_db_shard_groups;
#[path = "rds/op_describe_db_snapshots.rs"]
mod op_describe_db_snapshots;
#[path = "rds/op_describe_db_subnet_groups.rs"]
mod op_describe_db_subnet_groups;
#[path = "rds/op_describe_event_subscriptions.rs"]
mod op_describe_event_subscriptions;
#[path = "rds/op_describe_export_tasks.rs"]
mod op_describe_export_tasks;
#[path = "rds/op_describe_global_clusters.rs"]
mod op_describe_global_clusters;
#[path = "rds/op_describe_integrations.rs"]
mod op_describe_integrations;
#[path = "rds/op_describe_option_groups.rs"]
mod op_describe_option_groups;
#[path = "rds/op_describe_pending_maintenance_actions.rs"]
mod op_describe_pending_maintenance_actions;
#[path = "rds/op_describe_reserved_db_instances.rs"]
mod op_describe_reserved_db_instances;
#[path = "rds/op_describe_tenant_databases.rs"]
mod op_describe_tenant_databases;

fn client(context: &Context) -> Result<aws_sdk_rds::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_rds::Client>("aws_sdk_rds", context.max_body_bytes(), || {
        let config = aws_sdk_rds::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_rds::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeAccountAttributes" | "describe_account_attributes" | "DescribeBlueGreenDeployments" | "describe_blue_green_deployments" | "DescribeDBCapacityReservations" | "describe_db_capacity_reservations" | "DescribeDBClusterAutomatedBackups" | "describe_db_cluster_automated_backups" | "DescribeDBClusterEndpoints" | "describe_db_cluster_endpoints" | "DescribeDBClusterParameterGroups" | "describe_db_cluster_parameter_groups" | "DescribeDBClusterParameters" | "describe_db_cluster_parameters" | "DescribeDBClusterSnapshots" | "describe_db_cluster_snapshots" | "DescribeDBClusters" | "describe_db_clusters" | "DescribeDBInstanceAutomatedBackups" | "describe_db_instance_automated_backups" | "DescribeDBInstances" | "describe_db_instances" | "DescribeDBParameterGroups" | "describe_db_parameter_groups" | "DescribeDBParameters" | "describe_db_parameters" | "DescribeDBProxies" | "describe_db_proxies" | "DescribeDBProxyEndpoints" | "describe_db_proxy_endpoints" | "DescribeDBSecurityGroups" | "describe_db_security_groups" | "DescribeDBShardGroups" | "describe_db_shard_groups" | "DescribeDBSnapshots" | "describe_db_snapshots" | "DescribeDBSubnetGroups" | "describe_db_subnet_groups" | "DescribeEventSubscriptions" | "describe_event_subscriptions" | "DescribeExportTasks" | "describe_export_tasks" | "DescribeGlobalClusters" | "describe_global_clusters" | "DescribeIntegrations" | "describe_integrations" | "DescribeOptionGroups" | "describe_option_groups" | "DescribePendingMaintenanceActions" | "describe_pending_maintenance_actions" | "DescribeReservedDBInstances" | "describe_reserved_db_instances" | "DescribeTenantDatabases" | "describe_tenant_databases")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccountAttributes" | "describe_account_attributes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_account_attributes::invoke(context, input)); future.await }
        "DescribeBlueGreenDeployments" | "describe_blue_green_deployments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_blue_green_deployments::invoke(context, input)); future.await }
        "DescribeDBCapacityReservations" | "describe_db_capacity_reservations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_capacity_reservations::invoke(context, input)); future.await }
        "DescribeDBClusterAutomatedBackups" | "describe_db_cluster_automated_backups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_cluster_automated_backups::invoke(context, input)); future.await }
        "DescribeDBClusterEndpoints" | "describe_db_cluster_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_cluster_endpoints::invoke(context, input)); future.await }
        "DescribeDBClusterParameterGroups" | "describe_db_cluster_parameter_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_cluster_parameter_groups::invoke(context, input)); future.await }
        "DescribeDBClusterParameters" | "describe_db_cluster_parameters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_cluster_parameters::invoke(context, input)); future.await }
        "DescribeDBClusterSnapshots" | "describe_db_cluster_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_cluster_snapshots::invoke(context, input)); future.await }
        "DescribeDBClusters" | "describe_db_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_clusters::invoke(context, input)); future.await }
        "DescribeDBInstanceAutomatedBackups" | "describe_db_instance_automated_backups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_instance_automated_backups::invoke(context, input)); future.await }
        "DescribeDBInstances" | "describe_db_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_instances::invoke(context, input)); future.await }
        "DescribeDBParameterGroups" | "describe_db_parameter_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_parameter_groups::invoke(context, input)); future.await }
        "DescribeDBParameters" | "describe_db_parameters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_parameters::invoke(context, input)); future.await }
        "DescribeDBProxies" | "describe_db_proxies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_proxies::invoke(context, input)); future.await }
        "DescribeDBProxyEndpoints" | "describe_db_proxy_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_proxy_endpoints::invoke(context, input)); future.await }
        "DescribeDBSecurityGroups" | "describe_db_security_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_security_groups::invoke(context, input)); future.await }
        "DescribeDBShardGroups" | "describe_db_shard_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_shard_groups::invoke(context, input)); future.await }
        "DescribeDBSnapshots" | "describe_db_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_snapshots::invoke(context, input)); future.await }
        "DescribeDBSubnetGroups" | "describe_db_subnet_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_subnet_groups::invoke(context, input)); future.await }
        "DescribeEventSubscriptions" | "describe_event_subscriptions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_event_subscriptions::invoke(context, input)); future.await }
        "DescribeExportTasks" | "describe_export_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_export_tasks::invoke(context, input)); future.await }
        "DescribeGlobalClusters" | "describe_global_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_global_clusters::invoke(context, input)); future.await }
        "DescribeIntegrations" | "describe_integrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_integrations::invoke(context, input)); future.await }
        "DescribeOptionGroups" | "describe_option_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_option_groups::invoke(context, input)); future.await }
        "DescribePendingMaintenanceActions" | "describe_pending_maintenance_actions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_pending_maintenance_actions::invoke(context, input)); future.await }
        "DescribeReservedDBInstances" | "describe_reserved_db_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_reserved_db_instances::invoke(context, input)); future.await }
        "DescribeTenantDatabases" | "describe_tenant_databases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_tenant_databases::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "rds"))),
    }
}
