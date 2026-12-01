use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeGlobalNetworks" | "describe_global_networks" => true,
        "GetConnections" | "get_connections" => true,
        "GetDevices" | "get_devices" => true,
        "GetLinks" | "get_links" => true,
        "GetSites" | "get_sites" => true,
        "ListAttachments" | "list_attachments" => true,
        "ListConnectPeers" | "list_connect_peers" => true,
        "ListContextStores" | "list_context_stores" => true,
        "ListPeerings" | "list_peerings" => true,
        "ListSseConnectTransitGatewayAttachments" | "list_sse_connect_transit_gateway_attachments" => true,
        "ListSseConnects" | "list_sse_connects" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeGlobalNetworks" | "describe_global_networks" => op_describe_global_networks::invoke(context, input).await,
        "GetConnections" | "get_connections" => op_get_connections::invoke(context, input).await,
        "GetDevices" | "get_devices" => op_get_devices::invoke(context, input).await,
        "GetLinks" | "get_links" => op_get_links::invoke(context, input).await,
        "GetSites" | "get_sites" => op_get_sites::invoke(context, input).await,
        "ListAttachments" | "list_attachments" => op_list_attachments::invoke(context, input).await,
        "ListConnectPeers" | "list_connect_peers" => op_list_connect_peers::invoke(context, input).await,
        "ListContextStores" | "list_context_stores" => op_list_context_stores::invoke(context, input).await,
        "ListPeerings" | "list_peerings" => op_list_peerings::invoke(context, input).await,
        "ListSseConnectTransitGatewayAttachments" | "list_sse_connect_transit_gateway_attachments" => op_list_sse_connect_transit_gateway_attachments::invoke(context, input).await,
        "ListSseConnects" | "list_sse_connects" => op_list_sse_connects::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "networkmanager"))),
    }
}
