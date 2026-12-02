use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateCacheSubnetGroup" | "create_cache_subnet_group" | "CreateReplicationGroup" | "create_replication_group" | "CreateServerlessCache" | "create_serverless_cache" | "CreateUserGroup" | "create_user_group" | "DescribeReservedCacheNodesOfferings" | "describe_reserved_cache_nodes_offerings" | "PurchaseReservedCacheNodesOffering" | "purchase_reserved_cache_nodes_offering")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCacheSubnetGroup" | "create_cache_subnet_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cache_subnet_group::invoke(context, input)); future.await }
        "CreateReplicationGroup" | "create_replication_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_replication_group::invoke(context, input)); future.await }
        "CreateServerlessCache" | "create_serverless_cache" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_serverless_cache::invoke(context, input)); future.await }
        "CreateUserGroup" | "create_user_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_user_group::invoke(context, input)); future.await }
        "DescribeReservedCacheNodesOfferings" | "describe_reserved_cache_nodes_offerings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_reserved_cache_nodes_offerings::invoke(context, input)); future.await }
        "PurchaseReservedCacheNodesOffering" | "purchase_reserved_cache_nodes_offering" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_purchase_reserved_cache_nodes_offering::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elasticache"))),
    }
}
