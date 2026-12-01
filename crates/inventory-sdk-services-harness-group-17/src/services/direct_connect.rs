use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "direct_connect/op_create_connection.rs"]
mod op_create_connection;
#[path = "direct_connect/op_create_direct_connect_gateway.rs"]
mod op_create_direct_connect_gateway;
#[path = "direct_connect/op_create_private_virtual_interface.rs"]
mod op_create_private_virtual_interface;
#[path = "direct_connect/op_describe_locations.rs"]
mod op_describe_locations;

fn client(context: &Context) -> Result<aws_sdk_directconnect::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_directconnect::Client>("aws_sdk_directconnect", context.max_body_bytes(), || {
        let config = aws_sdk_directconnect::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_directconnect::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateConnection" | "create_connection" => true,
        "CreateDirectConnectGateway" | "create_direct_connect_gateway" => true,
        "CreatePrivateVirtualInterface" | "create_private_virtual_interface" => true,
        "DescribeLocations" | "describe_locations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateConnection" | "create_connection" => op_create_connection::invoke(context, input).await,
        "CreateDirectConnectGateway" | "create_direct_connect_gateway" => op_create_direct_connect_gateway::invoke(context, input).await,
        "CreatePrivateVirtualInterface" | "create_private_virtual_interface" => op_create_private_virtual_interface::invoke(context, input).await,
        "DescribeLocations" | "describe_locations" => op_describe_locations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "direct-connect"))),
    }
}
