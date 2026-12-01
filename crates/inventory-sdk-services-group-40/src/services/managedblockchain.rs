use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "managedblockchain/op_list_accessors.rs"]
mod op_list_accessors;
#[path = "managedblockchain/op_list_members.rs"]
mod op_list_members;
#[path = "managedblockchain/op_list_networks.rs"]
mod op_list_networks;

fn client(context: &Context) -> Result<aws_sdk_managedblockchain::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_managedblockchain::Client>("aws_sdk_managedblockchain", context.max_body_bytes(), || {
        let config = aws_sdk_managedblockchain::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_managedblockchain::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListAccessors" | "list_accessors" => true,
        "ListMembers" | "list_members" => true,
        "ListNetworks" | "list_networks" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAccessors" | "list_accessors" => op_list_accessors::invoke(context, input).await,
        "ListMembers" | "list_members" => op_list_members::invoke(context, input).await,
        "ListNetworks" | "list_networks" => op_list_networks::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "managedblockchain"))),
    }
}
