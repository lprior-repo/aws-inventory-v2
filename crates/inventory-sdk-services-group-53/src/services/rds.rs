use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeAccountAttributes" | "describe_account_attributes" => true,
        "DescribeBlueGreenDeployments" | "describe_blue_green_deployments" => true,
        "DescribeDBCapacityReservations" | "describe_db_capacity_reservations" => true,
        "DescribeDBClusterAutomatedBackups" | "describe_db_cluster_automated_backups" => true,
        "DescribeDBClusterEndpoints" | "describe_db_cluster_endpoints" => true,
        "DescribeDBClusterParameterGroups" | "describe_db_cluster_parameter_groups" => true,
        "DescribeDBClusterParameters" | "describe_db_cluster_parameters" => true,
        "DescribeDBClusterSnapshots" | "describe_db_cluster_snapshots" => true,
        "DescribeDBClusters" | "describe_db_clusters" => true,
        "DescribeDBInstanceAutomatedBackups" | "describe_db_instance_automated_backups" => true,
        "DescribeDBInstances" | "describe_db_instances" => true,
        "DescribeDBParameterGroups" | "describe_db_parameter_groups" => true,
        "DescribeDBParameters" | "describe_db_parameters" => true,
        "DescribeDBProxies" | "describe_db_proxies" => true,
        "DescribeDBProxyEndpoints" | "describe_db_proxy_endpoints" => true,
        "DescribeDBSecurityGroups" | "describe_db_security_groups" => true,
        "DescribeDBShardGroups" | "describe_db_shard_groups" => true,
        "DescribeDBSnapshots" | "describe_db_snapshots" => true,
        "DescribeDBSubnetGroups" | "describe_db_subnet_groups" => true,
        "DescribeEventSubscriptions" | "describe_event_subscriptions" => true,
        "DescribeExportTasks" | "describe_export_tasks" => true,
        "DescribeGlobalClusters" | "describe_global_clusters" => true,
        "DescribeIntegrations" | "describe_integrations" => true,
        "DescribeOptionGroups" | "describe_option_groups" => true,
        "DescribePendingMaintenanceActions" | "describe_pending_maintenance_actions" => true,
        "DescribeReservedDBInstances" | "describe_reserved_db_instances" => true,
        "DescribeTenantDatabases" | "describe_tenant_databases" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccountAttributes" | "describe_account_attributes" => op_describe_account_attributes::invoke(context, input).await,
        "DescribeBlueGreenDeployments" | "describe_blue_green_deployments" => op_describe_blue_green_deployments::invoke(context, input).await,
        "DescribeDBCapacityReservations" | "describe_db_capacity_reservations" => op_describe_db_capacity_reservations::invoke(context, input).await,
        "DescribeDBClusterAutomatedBackups" | "describe_db_cluster_automated_backups" => op_describe_db_cluster_automated_backups::invoke(context, input).await,
        "DescribeDBClusterEndpoints" | "describe_db_cluster_endpoints" => op_describe_db_cluster_endpoints::invoke(context, input).await,
        "DescribeDBClusterParameterGroups" | "describe_db_cluster_parameter_groups" => op_describe_db_cluster_parameter_groups::invoke(context, input).await,
        "DescribeDBClusterParameters" | "describe_db_cluster_parameters" => op_describe_db_cluster_parameters::invoke(context, input).await,
        "DescribeDBClusterSnapshots" | "describe_db_cluster_snapshots" => op_describe_db_cluster_snapshots::invoke(context, input).await,
        "DescribeDBClusters" | "describe_db_clusters" => op_describe_db_clusters::invoke(context, input).await,
        "DescribeDBInstanceAutomatedBackups" | "describe_db_instance_automated_backups" => op_describe_db_instance_automated_backups::invoke(context, input).await,
        "DescribeDBInstances" | "describe_db_instances" => op_describe_db_instances::invoke(context, input).await,
        "DescribeDBParameterGroups" | "describe_db_parameter_groups" => op_describe_db_parameter_groups::invoke(context, input).await,
        "DescribeDBParameters" | "describe_db_parameters" => op_describe_db_parameters::invoke(context, input).await,
        "DescribeDBProxies" | "describe_db_proxies" => op_describe_db_proxies::invoke(context, input).await,
        "DescribeDBProxyEndpoints" | "describe_db_proxy_endpoints" => op_describe_db_proxy_endpoints::invoke(context, input).await,
        "DescribeDBSecurityGroups" | "describe_db_security_groups" => op_describe_db_security_groups::invoke(context, input).await,
        "DescribeDBShardGroups" | "describe_db_shard_groups" => op_describe_db_shard_groups::invoke(context, input).await,
        "DescribeDBSnapshots" | "describe_db_snapshots" => op_describe_db_snapshots::invoke(context, input).await,
        "DescribeDBSubnetGroups" | "describe_db_subnet_groups" => op_describe_db_subnet_groups::invoke(context, input).await,
        "DescribeEventSubscriptions" | "describe_event_subscriptions" => op_describe_event_subscriptions::invoke(context, input).await,
        "DescribeExportTasks" | "describe_export_tasks" => op_describe_export_tasks::invoke(context, input).await,
        "DescribeGlobalClusters" | "describe_global_clusters" => op_describe_global_clusters::invoke(context, input).await,
        "DescribeIntegrations" | "describe_integrations" => op_describe_integrations::invoke(context, input).await,
        "DescribeOptionGroups" | "describe_option_groups" => op_describe_option_groups::invoke(context, input).await,
        "DescribePendingMaintenanceActions" | "describe_pending_maintenance_actions" => op_describe_pending_maintenance_actions::invoke(context, input).await,
        "DescribeReservedDBInstances" | "describe_reserved_db_instances" => op_describe_reserved_db_instances::invoke(context, input).await,
        "DescribeTenantDatabases" | "describe_tenant_databases" => op_describe_tenant_databases::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "rds"))),
    }
}
