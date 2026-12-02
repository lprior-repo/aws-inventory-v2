use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "networkmanager/op_describe_global_networks.rs"]
mod op_describe_global_networks;
#[path = "networkmanager/op_get_connections.rs"]
mod op_get_connections;
#[path = "networkmanager/op_get_devices.rs"]
mod op_get_devices;
#[path = "networkmanager/op_get_links.rs"]
mod op_get_links;
#[path = "networkmanager/op_get_sites.rs"]
mod op_get_sites;
#[path = "networkmanager/op_list_attachments.rs"]
mod op_list_attachments;
#[path = "networkmanager/op_list_connect_peers.rs"]
mod op_list_connect_peers;
#[path = "networkmanager/op_list_context_stores.rs"]
mod op_list_context_stores;
#[path = "networkmanager/op_list_peerings.rs"]
mod op_list_peerings;
#[path = "networkmanager/op_list_sse_connect_transit_gateway_attachments.rs"]
mod op_list_sse_connect_transit_gateway_attachments;
#[path = "networkmanager/op_list_sse_connects.rs"]
mod op_list_sse_connects;

fn client(context: &Context) -> Result<aws_sdk_networkmanager::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_networkmanager::Client>("aws_sdk_networkmanager", context.max_body_bytes(), || {
        let config = aws_sdk_networkmanager::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_networkmanager::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeGlobalNetworks" | "describe_global_networks" | "GetConnections" | "get_connections" | "GetDevices" | "get_devices" | "GetLinks" | "get_links" | "GetSites" | "get_sites" | "ListAttachments" | "list_attachments" | "ListConnectPeers" | "list_connect_peers" | "ListContextStores" | "list_context_stores" | "ListPeerings" | "list_peerings" | "ListSseConnectTransitGatewayAttachments" | "list_sse_connect_transit_gateway_attachments" | "ListSseConnects" | "list_sse_connects")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeGlobalNetworks" | "describe_global_networks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_global_networks::invoke(context, input)); future.await }
        "GetConnections" | "get_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_connections::invoke(context, input)); future.await }
        "GetDevices" | "get_devices" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_devices::invoke(context, input)); future.await }
        "GetLinks" | "get_links" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_links::invoke(context, input)); future.await }
        "GetSites" | "get_sites" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_sites::invoke(context, input)); future.await }
        "ListAttachments" | "list_attachments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_attachments::invoke(context, input)); future.await }
        "ListConnectPeers" | "list_connect_peers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connect_peers::invoke(context, input)); future.await }
        "ListContextStores" | "list_context_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_context_stores::invoke(context, input)); future.await }
        "ListPeerings" | "list_peerings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_peerings::invoke(context, input)); future.await }
        "ListSseConnectTransitGatewayAttachments" | "list_sse_connect_transit_gateway_attachments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_sse_connect_transit_gateway_attachments::invoke(context, input)); future.await }
        "ListSseConnects" | "list_sse_connects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_sse_connects::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "networkmanager"))),
    }
}
