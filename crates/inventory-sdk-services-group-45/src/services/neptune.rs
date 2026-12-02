use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "neptune/op_describe_db_cluster_endpoints.rs"]
mod op_describe_db_cluster_endpoints;
#[path = "neptune/op_describe_db_cluster_parameter_groups.rs"]
mod op_describe_db_cluster_parameter_groups;
#[path = "neptune/op_describe_db_cluster_snapshots.rs"]
mod op_describe_db_cluster_snapshots;
#[path = "neptune/op_describe_db_clusters.rs"]
mod op_describe_db_clusters;
#[path = "neptune/op_describe_db_instances.rs"]
mod op_describe_db_instances;
#[path = "neptune/op_describe_db_parameter_groups.rs"]
mod op_describe_db_parameter_groups;
#[path = "neptune/op_describe_db_subnet_groups.rs"]
mod op_describe_db_subnet_groups;
#[path = "neptune/op_describe_event_subscriptions.rs"]
mod op_describe_event_subscriptions;
#[path = "neptune/op_describe_global_clusters.rs"]
mod op_describe_global_clusters;

fn client(context: &Context) -> Result<aws_sdk_neptune::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_neptune::Client>("aws_sdk_neptune", context.max_body_bytes(), || {
        let config = aws_sdk_neptune::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_neptune::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeDBClusterEndpoints" | "describe_db_cluster_endpoints" | "DescribeDBClusterParameterGroups" | "describe_db_cluster_parameter_groups" | "DescribeDBClusterSnapshots" | "describe_db_cluster_snapshots" | "DescribeDBClusters" | "describe_db_clusters" | "DescribeDBInstances" | "describe_db_instances" | "DescribeDBParameterGroups" | "describe_db_parameter_groups" | "DescribeDBSubnetGroups" | "describe_db_subnet_groups" | "DescribeEventSubscriptions" | "describe_event_subscriptions" | "DescribeGlobalClusters" | "describe_global_clusters")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDBClusterEndpoints" | "describe_db_cluster_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_cluster_endpoints::invoke(context, input)); future.await }
        "DescribeDBClusterParameterGroups" | "describe_db_cluster_parameter_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_cluster_parameter_groups::invoke(context, input)); future.await }
        "DescribeDBClusterSnapshots" | "describe_db_cluster_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_cluster_snapshots::invoke(context, input)); future.await }
        "DescribeDBClusters" | "describe_db_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_clusters::invoke(context, input)); future.await }
        "DescribeDBInstances" | "describe_db_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_instances::invoke(context, input)); future.await }
        "DescribeDBParameterGroups" | "describe_db_parameter_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_parameter_groups::invoke(context, input)); future.await }
        "DescribeDBSubnetGroups" | "describe_db_subnet_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_db_subnet_groups::invoke(context, input)); future.await }
        "DescribeEventSubscriptions" | "describe_event_subscriptions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_event_subscriptions::invoke(context, input)); future.await }
        "DescribeGlobalClusters" | "describe_global_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_global_clusters::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "neptune"))),
    }
}
