use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "networkmanager/op_create_connect_attachment.rs"]
mod op_create_connect_attachment;
#[path = "networkmanager/op_create_connect_peer.rs"]
mod op_create_connect_peer;
#[path = "networkmanager/op_create_connection.rs"]
mod op_create_connection;
#[path = "networkmanager/op_create_core_network.rs"]
mod op_create_core_network;
#[path = "networkmanager/op_create_device.rs"]
mod op_create_device;
#[path = "networkmanager/op_create_global_network.rs"]
mod op_create_global_network;
#[path = "networkmanager/op_create_link.rs"]
mod op_create_link;
#[path = "networkmanager/op_create_site.rs"]
mod op_create_site;
#[path = "networkmanager/op_create_transit_gateway_peering.rs"]
mod op_create_transit_gateway_peering;
#[path = "networkmanager/op_create_vpc_attachment.rs"]
mod op_create_vpc_attachment;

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
        "CreateConnectAttachment" | "create_connect_attachment" => true,
        "CreateConnectPeer" | "create_connect_peer" => true,
        "CreateConnection" | "create_connection" => true,
        "CreateCoreNetwork" | "create_core_network" => true,
        "CreateDevice" | "create_device" => true,
        "CreateGlobalNetwork" | "create_global_network" => true,
        "CreateLink" | "create_link" => true,
        "CreateSite" | "create_site" => true,
        "CreateTransitGatewayPeering" | "create_transit_gateway_peering" => true,
        "CreateVpcAttachment" | "create_vpc_attachment" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateConnectAttachment" | "create_connect_attachment" => op_create_connect_attachment::invoke(context, input).await,
        "CreateConnectPeer" | "create_connect_peer" => op_create_connect_peer::invoke(context, input).await,
        "CreateConnection" | "create_connection" => op_create_connection::invoke(context, input).await,
        "CreateCoreNetwork" | "create_core_network" => op_create_core_network::invoke(context, input).await,
        "CreateDevice" | "create_device" => op_create_device::invoke(context, input).await,
        "CreateGlobalNetwork" | "create_global_network" => op_create_global_network::invoke(context, input).await,
        "CreateLink" | "create_link" => op_create_link::invoke(context, input).await,
        "CreateSite" | "create_site" => op_create_site::invoke(context, input).await,
        "CreateTransitGatewayPeering" | "create_transit_gateway_peering" => op_create_transit_gateway_peering::invoke(context, input).await,
        "CreateVpcAttachment" | "create_vpc_attachment" => op_create_vpc_attachment::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "networkmanager"))),
    }
}
