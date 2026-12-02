use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "elasticache/op_describe_cache_clusters.rs"]
mod op_describe_cache_clusters;
#[path = "elasticache/op_describe_cache_parameter_groups.rs"]
mod op_describe_cache_parameter_groups;
#[path = "elasticache/op_describe_cache_security_groups.rs"]
mod op_describe_cache_security_groups;
#[path = "elasticache/op_describe_cache_subnet_groups.rs"]
mod op_describe_cache_subnet_groups;
#[path = "elasticache/op_describe_global_replication_groups.rs"]
mod op_describe_global_replication_groups;
#[path = "elasticache/op_describe_replication_groups.rs"]
mod op_describe_replication_groups;
#[path = "elasticache/op_describe_reserved_cache_nodes.rs"]
mod op_describe_reserved_cache_nodes;
#[path = "elasticache/op_describe_serverless_cache_snapshots.rs"]
mod op_describe_serverless_cache_snapshots;
#[path = "elasticache/op_describe_serverless_caches.rs"]
mod op_describe_serverless_caches;
#[path = "elasticache/op_describe_snapshots.rs"]
mod op_describe_snapshots;
#[path = "elasticache/op_describe_user_groups.rs"]
mod op_describe_user_groups;
#[path = "elasticache/op_describe_users.rs"]
mod op_describe_users;

fn client(context: &Context) -> Result<aws_sdk_elasticache::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_elasticache::Client>("aws_sdk_elasticache", context.max_body_bytes(), || {
        let config = aws_sdk_elasticache::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_elasticache::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeCacheClusters" | "describe_cache_clusters" | "DescribeCacheParameterGroups" | "describe_cache_parameter_groups" | "DescribeCacheSecurityGroups" | "describe_cache_security_groups" | "DescribeCacheSubnetGroups" | "describe_cache_subnet_groups" | "DescribeGlobalReplicationGroups" | "describe_global_replication_groups" | "DescribeReplicationGroups" | "describe_replication_groups" | "DescribeReservedCacheNodes" | "describe_reserved_cache_nodes" | "DescribeServerlessCacheSnapshots" | "describe_serverless_cache_snapshots" | "DescribeServerlessCaches" | "describe_serverless_caches" | "DescribeSnapshots" | "describe_snapshots" | "DescribeUserGroups" | "describe_user_groups" | "DescribeUsers" | "describe_users")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeCacheClusters" | "describe_cache_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_cache_clusters::invoke(context, input)); future.await }
        "DescribeCacheParameterGroups" | "describe_cache_parameter_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_cache_parameter_groups::invoke(context, input)); future.await }
        "DescribeCacheSecurityGroups" | "describe_cache_security_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_cache_security_groups::invoke(context, input)); future.await }
        "DescribeCacheSubnetGroups" | "describe_cache_subnet_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_cache_subnet_groups::invoke(context, input)); future.await }
        "DescribeGlobalReplicationGroups" | "describe_global_replication_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_global_replication_groups::invoke(context, input)); future.await }
        "DescribeReplicationGroups" | "describe_replication_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_replication_groups::invoke(context, input)); future.await }
        "DescribeReservedCacheNodes" | "describe_reserved_cache_nodes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_reserved_cache_nodes::invoke(context, input)); future.await }
        "DescribeServerlessCacheSnapshots" | "describe_serverless_cache_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_serverless_cache_snapshots::invoke(context, input)); future.await }
        "DescribeServerlessCaches" | "describe_serverless_caches" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_serverless_caches::invoke(context, input)); future.await }
        "DescribeSnapshots" | "describe_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_snapshots::invoke(context, input)); future.await }
        "DescribeUserGroups" | "describe_user_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_user_groups::invoke(context, input)); future.await }
        "DescribeUsers" | "describe_users" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_users::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elasticache"))),
    }
}
