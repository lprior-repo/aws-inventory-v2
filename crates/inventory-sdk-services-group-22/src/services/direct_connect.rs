use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "direct_connect/op_describe_connections.rs"]
mod op_describe_connections;
#[path = "direct_connect/op_describe_direct_connect_gateway_association_proposals.rs"]
mod op_describe_direct_connect_gateway_association_proposals;
#[path = "direct_connect/op_describe_direct_connect_gateway_associations.rs"]
mod op_describe_direct_connect_gateway_associations;
#[path = "direct_connect/op_describe_direct_connect_gateway_attachments.rs"]
mod op_describe_direct_connect_gateway_attachments;
#[path = "direct_connect/op_describe_direct_connect_gateways.rs"]
mod op_describe_direct_connect_gateways;
#[path = "direct_connect/op_describe_interconnects.rs"]
mod op_describe_interconnects;
#[path = "direct_connect/op_describe_lags.rs"]
mod op_describe_lags;
#[path = "direct_connect/op_describe_virtual_interfaces.rs"]
mod op_describe_virtual_interfaces;
#[path = "direct_connect/op_list_resiliency_groups.rs"]
mod op_list_resiliency_groups;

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
    matches!(operation, "DescribeConnections" | "describe_connections" | "DescribeDirectConnectGatewayAssociationProposals" | "describe_direct_connect_gateway_association_proposals" | "DescribeDirectConnectGatewayAssociations" | "describe_direct_connect_gateway_associations" | "DescribeDirectConnectGatewayAttachments" | "describe_direct_connect_gateway_attachments" | "DescribeDirectConnectGateways" | "describe_direct_connect_gateways" | "DescribeInterconnects" | "describe_interconnects" | "DescribeLags" | "describe_lags" | "DescribeVirtualInterfaces" | "describe_virtual_interfaces" | "ListResiliencyGroups" | "list_resiliency_groups")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeConnections" | "describe_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_connections::invoke(context, input)); future.await }
        "DescribeDirectConnectGatewayAssociationProposals" | "describe_direct_connect_gateway_association_proposals" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_direct_connect_gateway_association_proposals::invoke(context, input)); future.await }
        "DescribeDirectConnectGatewayAssociations" | "describe_direct_connect_gateway_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_direct_connect_gateway_associations::invoke(context, input)); future.await }
        "DescribeDirectConnectGatewayAttachments" | "describe_direct_connect_gateway_attachments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_direct_connect_gateway_attachments::invoke(context, input)); future.await }
        "DescribeDirectConnectGateways" | "describe_direct_connect_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_direct_connect_gateways::invoke(context, input)); future.await }
        "DescribeInterconnects" | "describe_interconnects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_interconnects::invoke(context, input)); future.await }
        "DescribeLags" | "describe_lags" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_lags::invoke(context, input)); future.await }
        "DescribeVirtualInterfaces" | "describe_virtual_interfaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_virtual_interfaces::invoke(context, input)); future.await }
        "ListResiliencyGroups" | "list_resiliency_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resiliency_groups::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "direct-connect"))),
    }
}
