use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "docdb/op_describe_db_cluster_parameter_groups.rs"]
mod op_describe_db_cluster_parameter_groups;
#[path = "docdb/op_describe_db_cluster_parameters.rs"]
mod op_describe_db_cluster_parameters;
#[path = "docdb/op_describe_db_cluster_snapshots.rs"]
mod op_describe_db_cluster_snapshots;
#[path = "docdb/op_describe_db_clusters.rs"]
mod op_describe_db_clusters;
#[path = "docdb/op_describe_db_instances.rs"]
mod op_describe_db_instances;
#[path = "docdb/op_describe_db_subnet_groups.rs"]
mod op_describe_db_subnet_groups;
#[path = "docdb/op_describe_event_subscriptions.rs"]
mod op_describe_event_subscriptions;
#[path = "docdb/op_describe_global_clusters.rs"]
mod op_describe_global_clusters;
#[path = "docdb/op_describe_pending_maintenance_actions.rs"]
mod op_describe_pending_maintenance_actions;

fn client(context: &Context) -> Result<aws_sdk_docdb::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_docdb::Client>("aws_sdk_docdb", context.max_body_bytes(), || {
        let config = aws_sdk_docdb::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_docdb::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeDBClusterParameterGroups" | "describe_db_cluster_parameter_groups" | "DescribeDBClusterParameters" | "describe_db_cluster_parameters" | "DescribeDBClusterSnapshots" | "describe_db_cluster_snapshots" | "DescribeDBClusters" | "describe_db_clusters" | "DescribeDBInstances" | "describe_db_instances" | "DescribeDBSubnetGroups" | "describe_db_subnet_groups" | "DescribeEventSubscriptions" | "describe_event_subscriptions" | "DescribeGlobalClusters" | "describe_global_clusters" | "DescribePendingMaintenanceActions" | "describe_pending_maintenance_actions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDBClusterParameterGroups" | "describe_db_cluster_parameter_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_cluster_parameter_groups::invoke(context, input)); future.await }
        "DescribeDBClusterParameters" | "describe_db_cluster_parameters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_cluster_parameters::invoke(context, input)); future.await }
        "DescribeDBClusterSnapshots" | "describe_db_cluster_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_cluster_snapshots::invoke(context, input)); future.await }
        "DescribeDBClusters" | "describe_db_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_clusters::invoke(context, input)); future.await }
        "DescribeDBInstances" | "describe_db_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_instances::invoke(context, input)); future.await }
        "DescribeDBSubnetGroups" | "describe_db_subnet_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_subnet_groups::invoke(context, input)); future.await }
        "DescribeEventSubscriptions" | "describe_event_subscriptions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_event_subscriptions::invoke(context, input)); future.await }
        "DescribeGlobalClusters" | "describe_global_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_global_clusters::invoke(context, input)); future.await }
        "DescribePendingMaintenanceActions" | "describe_pending_maintenance_actions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_pending_maintenance_actions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "docdb"))),
    }
}
