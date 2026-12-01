use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "mediaconnect/op_describe_bridge.rs"]
mod op_describe_bridge;
#[path = "mediaconnect/op_describe_gateway.rs"]
mod op_describe_gateway;
#[path = "mediaconnect/op_describe_gateway_instance.rs"]
mod op_describe_gateway_instance;
#[path = "mediaconnect/op_get_destination_endpoint.rs"]
mod op_get_destination_endpoint;
#[path = "mediaconnect/op_get_router_input.rs"]
mod op_get_router_input;
#[path = "mediaconnect/op_get_router_network_interface.rs"]
mod op_get_router_network_interface;
#[path = "mediaconnect/op_get_router_output.rs"]
mod op_get_router_output;
#[path = "mediaconnect/op_get_source_endpoint.rs"]
mod op_get_source_endpoint;
#[path = "mediaconnect/op_list_bridges.rs"]
mod op_list_bridges;
#[path = "mediaconnect/op_list_destination_endpoints.rs"]
mod op_list_destination_endpoints;
#[path = "mediaconnect/op_list_flows.rs"]
mod op_list_flows;
#[path = "mediaconnect/op_list_gateway_instances.rs"]
mod op_list_gateway_instances;
#[path = "mediaconnect/op_list_gateways.rs"]
mod op_list_gateways;
#[path = "mediaconnect/op_list_router_inputs.rs"]
mod op_list_router_inputs;
#[path = "mediaconnect/op_list_router_network_interfaces.rs"]
mod op_list_router_network_interfaces;
#[path = "mediaconnect/op_list_router_outputs.rs"]
mod op_list_router_outputs;
#[path = "mediaconnect/op_list_source_endpoints.rs"]
mod op_list_source_endpoints;

fn client(context: &Context) -> Result<aws_sdk_mediaconnect::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mediaconnect::Client>("aws_sdk_mediaconnect", context.max_body_bytes(), || {
        let config = aws_sdk_mediaconnect::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mediaconnect::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeBridge" | "describe_bridge" => true,
        "DescribeGateway" | "describe_gateway" => true,
        "DescribeGatewayInstance" | "describe_gateway_instance" => true,
        "GetDestinationEndpoint" | "get_destination_endpoint" => true,
        "GetRouterInput" | "get_router_input" => true,
        "GetRouterNetworkInterface" | "get_router_network_interface" => true,
        "GetRouterOutput" | "get_router_output" => true,
        "GetSourceEndpoint" | "get_source_endpoint" => true,
        "ListBridges" | "list_bridges" => true,
        "ListDestinationEndpoints" | "list_destination_endpoints" => true,
        "ListFlows" | "list_flows" => true,
        "ListGatewayInstances" | "list_gateway_instances" => true,
        "ListGateways" | "list_gateways" => true,
        "ListRouterInputs" | "list_router_inputs" => true,
        "ListRouterNetworkInterfaces" | "list_router_network_interfaces" => true,
        "ListRouterOutputs" | "list_router_outputs" => true,
        "ListSourceEndpoints" | "list_source_endpoints" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeBridge" | "describe_bridge" => op_describe_bridge::invoke(context, input).await,
        "DescribeGateway" | "describe_gateway" => op_describe_gateway::invoke(context, input).await,
        "DescribeGatewayInstance" | "describe_gateway_instance" => op_describe_gateway_instance::invoke(context, input).await,
        "GetDestinationEndpoint" | "get_destination_endpoint" => op_get_destination_endpoint::invoke(context, input).await,
        "GetRouterInput" | "get_router_input" => op_get_router_input::invoke(context, input).await,
        "GetRouterNetworkInterface" | "get_router_network_interface" => op_get_router_network_interface::invoke(context, input).await,
        "GetRouterOutput" | "get_router_output" => op_get_router_output::invoke(context, input).await,
        "GetSourceEndpoint" | "get_source_endpoint" => op_get_source_endpoint::invoke(context, input).await,
        "ListBridges" | "list_bridges" => op_list_bridges::invoke(context, input).await,
        "ListDestinationEndpoints" | "list_destination_endpoints" => op_list_destination_endpoints::invoke(context, input).await,
        "ListFlows" | "list_flows" => op_list_flows::invoke(context, input).await,
        "ListGatewayInstances" | "list_gateway_instances" => op_list_gateway_instances::invoke(context, input).await,
        "ListGateways" | "list_gateways" => op_list_gateways::invoke(context, input).await,
        "ListRouterInputs" | "list_router_inputs" => op_list_router_inputs::invoke(context, input).await,
        "ListRouterNetworkInterfaces" | "list_router_network_interfaces" => op_list_router_network_interfaces::invoke(context, input).await,
        "ListRouterOutputs" | "list_router_outputs" => op_list_router_outputs::invoke(context, input).await,
        "ListSourceEndpoints" | "list_source_endpoints" => op_list_source_endpoints::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mediaconnect"))),
    }
}
