use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeACLs" | "describe_acls" | "DescribeClusters" | "describe_clusters" | "DescribeMultiRegionClusters" | "describe_multi_region_clusters" | "DescribeParameterGroups" | "describe_parameter_groups" | "DescribeSnapshots" | "describe_snapshots" | "DescribeSubnetGroups" | "describe_subnet_groups" | "DescribeUsers" | "describe_users")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeACLs" | "describe_acls" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_acls::invoke(context, input)); future.await }
        "DescribeClusters" | "describe_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_clusters::invoke(context, input)); future.await }
        "DescribeMultiRegionClusters" | "describe_multi_region_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_multi_region_clusters::invoke(context, input)); future.await }
        "DescribeParameterGroups" | "describe_parameter_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_parameter_groups::invoke(context, input)); future.await }
        "DescribeSnapshots" | "describe_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_snapshots::invoke(context, input)); future.await }
        "DescribeSubnetGroups" | "describe_subnet_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_subnet_groups::invoke(context, input)); future.await }
        "DescribeUsers" | "describe_users" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_users::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "memorydb"))),
    }
}
