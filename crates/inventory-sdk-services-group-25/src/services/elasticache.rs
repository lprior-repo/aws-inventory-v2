use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeCacheClusters" | "describe_cache_clusters" => true,
        "DescribeCacheParameterGroups" | "describe_cache_parameter_groups" => true,
        "DescribeCacheSecurityGroups" | "describe_cache_security_groups" => true,
        "DescribeCacheSubnetGroups" | "describe_cache_subnet_groups" => true,
        "DescribeGlobalReplicationGroups" | "describe_global_replication_groups" => true,
        "DescribeReplicationGroups" | "describe_replication_groups" => true,
        "DescribeReservedCacheNodes" | "describe_reserved_cache_nodes" => true,
        "DescribeServerlessCacheSnapshots" | "describe_serverless_cache_snapshots" => true,
        "DescribeServerlessCaches" | "describe_serverless_caches" => true,
        "DescribeSnapshots" | "describe_snapshots" => true,
        "DescribeUserGroups" | "describe_user_groups" => true,
        "DescribeUsers" | "describe_users" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeCacheClusters" | "describe_cache_clusters" => op_describe_cache_clusters::invoke(context, input).await,
        "DescribeCacheParameterGroups" | "describe_cache_parameter_groups" => op_describe_cache_parameter_groups::invoke(context, input).await,
        "DescribeCacheSecurityGroups" | "describe_cache_security_groups" => op_describe_cache_security_groups::invoke(context, input).await,
        "DescribeCacheSubnetGroups" | "describe_cache_subnet_groups" => op_describe_cache_subnet_groups::invoke(context, input).await,
        "DescribeGlobalReplicationGroups" | "describe_global_replication_groups" => op_describe_global_replication_groups::invoke(context, input).await,
        "DescribeReplicationGroups" | "describe_replication_groups" => op_describe_replication_groups::invoke(context, input).await,
        "DescribeReservedCacheNodes" | "describe_reserved_cache_nodes" => op_describe_reserved_cache_nodes::invoke(context, input).await,
        "DescribeServerlessCacheSnapshots" | "describe_serverless_cache_snapshots" => op_describe_serverless_cache_snapshots::invoke(context, input).await,
        "DescribeServerlessCaches" | "describe_serverless_caches" => op_describe_serverless_caches::invoke(context, input).await,
        "DescribeSnapshots" | "describe_snapshots" => op_describe_snapshots::invoke(context, input).await,
        "DescribeUserGroups" | "describe_user_groups" => op_describe_user_groups::invoke(context, input).await,
        "DescribeUsers" | "describe_users" => op_describe_users::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elasticache"))),
    }
}
