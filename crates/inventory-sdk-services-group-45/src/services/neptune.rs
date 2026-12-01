use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeDBClusterEndpoints" | "describe_db_cluster_endpoints" => true,
        "DescribeDBClusterParameterGroups" | "describe_db_cluster_parameter_groups" => true,
        "DescribeDBClusterSnapshots" | "describe_db_cluster_snapshots" => true,
        "DescribeDBClusters" | "describe_db_clusters" => true,
        "DescribeDBInstances" | "describe_db_instances" => true,
        "DescribeDBParameterGroups" | "describe_db_parameter_groups" => true,
        "DescribeDBSubnetGroups" | "describe_db_subnet_groups" => true,
        "DescribeEventSubscriptions" | "describe_event_subscriptions" => true,
        "DescribeGlobalClusters" | "describe_global_clusters" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDBClusterEndpoints" | "describe_db_cluster_endpoints" => op_describe_db_cluster_endpoints::invoke(context, input).await,
        "DescribeDBClusterParameterGroups" | "describe_db_cluster_parameter_groups" => op_describe_db_cluster_parameter_groups::invoke(context, input).await,
        "DescribeDBClusterSnapshots" | "describe_db_cluster_snapshots" => op_describe_db_cluster_snapshots::invoke(context, input).await,
        "DescribeDBClusters" | "describe_db_clusters" => op_describe_db_clusters::invoke(context, input).await,
        "DescribeDBInstances" | "describe_db_instances" => op_describe_db_instances::invoke(context, input).await,
        "DescribeDBParameterGroups" | "describe_db_parameter_groups" => op_describe_db_parameter_groups::invoke(context, input).await,
        "DescribeDBSubnetGroups" | "describe_db_subnet_groups" => op_describe_db_subnet_groups::invoke(context, input).await,
        "DescribeEventSubscriptions" | "describe_event_subscriptions" => op_describe_event_subscriptions::invoke(context, input).await,
        "DescribeGlobalClusters" | "describe_global_clusters" => op_describe_global_clusters::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "neptune"))),
    }
}
