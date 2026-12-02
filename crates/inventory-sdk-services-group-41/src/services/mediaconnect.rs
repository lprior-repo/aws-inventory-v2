use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeBridge" | "describe_bridge" | "DescribeGateway" | "describe_gateway" | "DescribeGatewayInstance" | "describe_gateway_instance" | "GetDestinationEndpoint" | "get_destination_endpoint" | "GetRouterInput" | "get_router_input" | "GetRouterNetworkInterface" | "get_router_network_interface" | "GetRouterOutput" | "get_router_output" | "GetSourceEndpoint" | "get_source_endpoint" | "ListBridges" | "list_bridges" | "ListDestinationEndpoints" | "list_destination_endpoints" | "ListFlows" | "list_flows" | "ListGatewayInstances" | "list_gateway_instances" | "ListGateways" | "list_gateways" | "ListRouterInputs" | "list_router_inputs" | "ListRouterNetworkInterfaces" | "list_router_network_interfaces" | "ListRouterOutputs" | "list_router_outputs" | "ListSourceEndpoints" | "list_source_endpoints")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeBridge" | "describe_bridge" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_bridge::invoke(context, input)); future.await }
        "DescribeGateway" | "describe_gateway" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_gateway::invoke(context, input)); future.await }
        "DescribeGatewayInstance" | "describe_gateway_instance" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_gateway_instance::invoke(context, input)); future.await }
        "GetDestinationEndpoint" | "get_destination_endpoint" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_destination_endpoint::invoke(context, input)); future.await }
        "GetRouterInput" | "get_router_input" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_router_input::invoke(context, input)); future.await }
        "GetRouterNetworkInterface" | "get_router_network_interface" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_router_network_interface::invoke(context, input)); future.await }
        "GetRouterOutput" | "get_router_output" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_router_output::invoke(context, input)); future.await }
        "GetSourceEndpoint" | "get_source_endpoint" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_source_endpoint::invoke(context, input)); future.await }
        "ListBridges" | "list_bridges" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_bridges::invoke(context, input)); future.await }
        "ListDestinationEndpoints" | "list_destination_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_destination_endpoints::invoke(context, input)); future.await }
        "ListFlows" | "list_flows" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_flows::invoke(context, input)); future.await }
        "ListGatewayInstances" | "list_gateway_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_gateway_instances::invoke(context, input)); future.await }
        "ListGateways" | "list_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_gateways::invoke(context, input)); future.await }
        "ListRouterInputs" | "list_router_inputs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_router_inputs::invoke(context, input)); future.await }
        "ListRouterNetworkInterfaces" | "list_router_network_interfaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_router_network_interfaces::invoke(context, input)); future.await }
        "ListRouterOutputs" | "list_router_outputs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_router_outputs::invoke(context, input)); future.await }
        "ListSourceEndpoints" | "list_source_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_source_endpoints::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mediaconnect"))),
    }
}
