use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "wickr/op_get_network.rs"]
mod op_get_network;
#[path = "wickr/op_list_bots.rs"]
mod op_list_bots;
#[path = "wickr/op_list_networks.rs"]
mod op_list_networks;

fn client(context: &Context) -> Result<aws_sdk_wickr::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_wickr::Client>("aws_sdk_wickr", context.max_body_bytes(), || {
        let config = aws_sdk_wickr::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_wickr::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetNetwork" | "get_network" | "ListBots" | "list_bots" | "ListNetworks" | "list_networks")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetNetwork" | "get_network" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_network::invoke(context, input)); future.await }
        "ListBots" | "list_bots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_bots::invoke(context, input)); future.await }
        "ListNetworks" | "list_networks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_networks::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "wickr"))),
    }
}
