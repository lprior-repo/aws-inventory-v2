use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateConnectAttachment" | "create_connect_attachment" | "CreateConnectPeer" | "create_connect_peer" | "CreateConnection" | "create_connection" | "CreateCoreNetwork" | "create_core_network" | "CreateDevice" | "create_device" | "CreateGlobalNetwork" | "create_global_network" | "CreateLink" | "create_link" | "CreateSite" | "create_site" | "CreateTransitGatewayPeering" | "create_transit_gateway_peering" | "CreateVpcAttachment" | "create_vpc_attachment")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateConnectAttachment" | "create_connect_attachment" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_connect_attachment::invoke(context, input)); future.await }
        "CreateConnectPeer" | "create_connect_peer" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_connect_peer::invoke(context, input)); future.await }
        "CreateConnection" | "create_connection" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_connection::invoke(context, input)); future.await }
        "CreateCoreNetwork" | "create_core_network" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_core_network::invoke(context, input)); future.await }
        "CreateDevice" | "create_device" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_device::invoke(context, input)); future.await }
        "CreateGlobalNetwork" | "create_global_network" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_global_network::invoke(context, input)); future.await }
        "CreateLink" | "create_link" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_link::invoke(context, input)); future.await }
        "CreateSite" | "create_site" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_site::invoke(context, input)); future.await }
        "CreateTransitGatewayPeering" | "create_transit_gateway_peering" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_transit_gateway_peering::invoke(context, input)); future.await }
        "CreateVpcAttachment" | "create_vpc_attachment" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_vpc_attachment::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "networkmanager"))),
    }
}
