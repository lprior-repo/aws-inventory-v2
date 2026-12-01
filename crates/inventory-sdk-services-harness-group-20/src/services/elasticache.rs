use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "elasticache/op_create_cache_subnet_group.rs"]
mod op_create_cache_subnet_group;
#[path = "elasticache/op_create_replication_group.rs"]
mod op_create_replication_group;
#[path = "elasticache/op_create_serverless_cache.rs"]
mod op_create_serverless_cache;
#[path = "elasticache/op_create_user_group.rs"]
mod op_create_user_group;
#[path = "elasticache/op_describe_reserved_cache_nodes_offerings.rs"]
mod op_describe_reserved_cache_nodes_offerings;
#[path = "elasticache/op_purchase_reserved_cache_nodes_offering.rs"]
mod op_purchase_reserved_cache_nodes_offering;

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
        "CreateCacheSubnetGroup" | "create_cache_subnet_group" => true,
        "CreateReplicationGroup" | "create_replication_group" => true,
        "CreateServerlessCache" | "create_serverless_cache" => true,
        "CreateUserGroup" | "create_user_group" => true,
        "DescribeReservedCacheNodesOfferings" | "describe_reserved_cache_nodes_offerings" => true,
        "PurchaseReservedCacheNodesOffering" | "purchase_reserved_cache_nodes_offering" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCacheSubnetGroup" | "create_cache_subnet_group" => op_create_cache_subnet_group::invoke(context, input).await,
        "CreateReplicationGroup" | "create_replication_group" => op_create_replication_group::invoke(context, input).await,
        "CreateServerlessCache" | "create_serverless_cache" => op_create_serverless_cache::invoke(context, input).await,
        "CreateUserGroup" | "create_user_group" => op_create_user_group::invoke(context, input).await,
        "DescribeReservedCacheNodesOfferings" | "describe_reserved_cache_nodes_offerings" => op_describe_reserved_cache_nodes_offerings::invoke(context, input).await,
        "PurchaseReservedCacheNodesOffering" | "purchase_reserved_cache_nodes_offering" => op_purchase_reserved_cache_nodes_offering::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elasticache"))),
    }
}
