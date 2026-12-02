use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "storage_gateway/op_describe_tape_archives.rs"]
mod op_describe_tape_archives;
#[path = "storage_gateway/op_list_automatic_tape_creation_policies.rs"]
mod op_list_automatic_tape_creation_policies;
#[path = "storage_gateway/op_list_cache_reports.rs"]
mod op_list_cache_reports;
#[path = "storage_gateway/op_list_file_shares.rs"]
mod op_list_file_shares;
#[path = "storage_gateway/op_list_file_system_associations.rs"]
mod op_list_file_system_associations;
#[path = "storage_gateway/op_list_gateways.rs"]
mod op_list_gateways;
#[path = "storage_gateway/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "storage_gateway/op_list_tape_pools.rs"]
mod op_list_tape_pools;
#[path = "storage_gateway/op_list_tapes.rs"]
mod op_list_tapes;
#[path = "storage_gateway/op_list_volumes.rs"]
mod op_list_volumes;

fn client(context: &Context) -> Result<aws_sdk_storagegateway::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_storagegateway::Client>("aws_sdk_storagegateway", context.max_body_bytes(), || {
        let config = aws_sdk_storagegateway::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_storagegateway::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeTapeArchives" | "describe_tape_archives" | "ListAutomaticTapeCreationPolicies" | "list_automatic_tape_creation_policies" | "ListCacheReports" | "list_cache_reports" | "ListFileShares" | "list_file_shares" | "ListFileSystemAssociations" | "list_file_system_associations" | "ListGateways" | "list_gateways" | "ListTagsForResource" | "list_tags_for_resource" | "ListTapePools" | "list_tape_pools" | "ListTapes" | "list_tapes" | "ListVolumes" | "list_volumes")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeTapeArchives" | "describe_tape_archives" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_tape_archives::invoke(context, input)); future.await }
        "ListAutomaticTapeCreationPolicies" | "list_automatic_tape_creation_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_automatic_tape_creation_policies::invoke(context, input)); future.await }
        "ListCacheReports" | "list_cache_reports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cache_reports::invoke(context, input)); future.await }
        "ListFileShares" | "list_file_shares" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_file_shares::invoke(context, input)); future.await }
        "ListFileSystemAssociations" | "list_file_system_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_file_system_associations::invoke(context, input)); future.await }
        "ListGateways" | "list_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_gateways::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListTapePools" | "list_tape_pools" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tape_pools::invoke(context, input)); future.await }
        "ListTapes" | "list_tapes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tapes::invoke(context, input)); future.await }
        "ListVolumes" | "list_volumes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_volumes::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "storage-gateway"))),
    }
}
