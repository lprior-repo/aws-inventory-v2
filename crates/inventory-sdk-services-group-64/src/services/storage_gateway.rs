use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeTapeArchives" | "describe_tape_archives" => true,
        "ListAutomaticTapeCreationPolicies" | "list_automatic_tape_creation_policies" => true,
        "ListCacheReports" | "list_cache_reports" => true,
        "ListFileShares" | "list_file_shares" => true,
        "ListFileSystemAssociations" | "list_file_system_associations" => true,
        "ListGateways" | "list_gateways" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListTapePools" | "list_tape_pools" => true,
        "ListTapes" | "list_tapes" => true,
        "ListVolumes" | "list_volumes" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeTapeArchives" | "describe_tape_archives" => op_describe_tape_archives::invoke(context, input).await,
        "ListAutomaticTapeCreationPolicies" | "list_automatic_tape_creation_policies" => op_list_automatic_tape_creation_policies::invoke(context, input).await,
        "ListCacheReports" | "list_cache_reports" => op_list_cache_reports::invoke(context, input).await,
        "ListFileShares" | "list_file_shares" => op_list_file_shares::invoke(context, input).await,
        "ListFileSystemAssociations" | "list_file_system_associations" => op_list_file_system_associations::invoke(context, input).await,
        "ListGateways" | "list_gateways" => op_list_gateways::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListTapePools" | "list_tape_pools" => op_list_tape_pools::invoke(context, input).await,
        "ListTapes" | "list_tapes" => op_list_tapes::invoke(context, input).await,
        "ListVolumes" | "list_volumes" => op_list_volumes::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "storage-gateway"))),
    }
}
