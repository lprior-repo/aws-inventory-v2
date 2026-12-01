use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeConnections" | "describe_connections" => true,
        "DescribeDirectConnectGatewayAssociationProposals" | "describe_direct_connect_gateway_association_proposals" => true,
        "DescribeDirectConnectGatewayAssociations" | "describe_direct_connect_gateway_associations" => true,
        "DescribeDirectConnectGatewayAttachments" | "describe_direct_connect_gateway_attachments" => true,
        "DescribeDirectConnectGateways" | "describe_direct_connect_gateways" => true,
        "DescribeInterconnects" | "describe_interconnects" => true,
        "DescribeLags" | "describe_lags" => true,
        "DescribeVirtualInterfaces" | "describe_virtual_interfaces" => true,
        "ListResiliencyGroups" | "list_resiliency_groups" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeConnections" | "describe_connections" => op_describe_connections::invoke(context, input).await,
        "DescribeDirectConnectGatewayAssociationProposals" | "describe_direct_connect_gateway_association_proposals" => op_describe_direct_connect_gateway_association_proposals::invoke(context, input).await,
        "DescribeDirectConnectGatewayAssociations" | "describe_direct_connect_gateway_associations" => op_describe_direct_connect_gateway_associations::invoke(context, input).await,
        "DescribeDirectConnectGatewayAttachments" | "describe_direct_connect_gateway_attachments" => op_describe_direct_connect_gateway_attachments::invoke(context, input).await,
        "DescribeDirectConnectGateways" | "describe_direct_connect_gateways" => op_describe_direct_connect_gateways::invoke(context, input).await,
        "DescribeInterconnects" | "describe_interconnects" => op_describe_interconnects::invoke(context, input).await,
        "DescribeLags" | "describe_lags" => op_describe_lags::invoke(context, input).await,
        "DescribeVirtualInterfaces" | "describe_virtual_interfaces" => op_describe_virtual_interfaces::invoke(context, input).await,
        "ListResiliencyGroups" | "list_resiliency_groups" => op_list_resiliency_groups::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "direct-connect"))),
    }
}
