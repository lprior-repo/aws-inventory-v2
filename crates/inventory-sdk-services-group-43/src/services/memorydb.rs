use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "memorydb/op_describe_acls.rs"]
mod op_describe_acls;
#[path = "memorydb/op_describe_clusters.rs"]
mod op_describe_clusters;
#[path = "memorydb/op_describe_multi_region_clusters.rs"]
mod op_describe_multi_region_clusters;
#[path = "memorydb/op_describe_parameter_groups.rs"]
mod op_describe_parameter_groups;
#[path = "memorydb/op_describe_snapshots.rs"]
mod op_describe_snapshots;
#[path = "memorydb/op_describe_subnet_groups.rs"]
mod op_describe_subnet_groups;
#[path = "memorydb/op_describe_users.rs"]
mod op_describe_users;

fn client(context: &Context) -> Result<aws_sdk_memorydb::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_memorydb::Client>("aws_sdk_memorydb", context.max_body_bytes(), || {
        let config = aws_sdk_memorydb::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_memorydb::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeACLs" | "describe_acls" => true,
        "DescribeClusters" | "describe_clusters" => true,
        "DescribeMultiRegionClusters" | "describe_multi_region_clusters" => true,
        "DescribeParameterGroups" | "describe_parameter_groups" => true,
        "DescribeSnapshots" | "describe_snapshots" => true,
        "DescribeSubnetGroups" | "describe_subnet_groups" => true,
        "DescribeUsers" | "describe_users" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeACLs" | "describe_acls" => op_describe_acls::invoke(context, input).await,
        "DescribeClusters" | "describe_clusters" => op_describe_clusters::invoke(context, input).await,
        "DescribeMultiRegionClusters" | "describe_multi_region_clusters" => op_describe_multi_region_clusters::invoke(context, input).await,
        "DescribeParameterGroups" | "describe_parameter_groups" => op_describe_parameter_groups::invoke(context, input).await,
        "DescribeSnapshots" | "describe_snapshots" => op_describe_snapshots::invoke(context, input).await,
        "DescribeSubnetGroups" | "describe_subnet_groups" => op_describe_subnet_groups::invoke(context, input).await,
        "DescribeUsers" | "describe_users" => op_describe_users::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "memorydb"))),
    }
}
