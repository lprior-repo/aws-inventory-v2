use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "global_accelerator/op_describe_accelerator.rs"]
mod op_describe_accelerator;
#[path = "global_accelerator/op_list_accelerators.rs"]
mod op_list_accelerators;
#[path = "global_accelerator/op_list_byoip_cidrs.rs"]
mod op_list_byoip_cidrs;
#[path = "global_accelerator/op_list_cross_account_attachments.rs"]
mod op_list_cross_account_attachments;
#[path = "global_accelerator/op_list_custom_routing_accelerators.rs"]
mod op_list_custom_routing_accelerators;
#[path = "global_accelerator/op_list_custom_routing_endpoint_groups.rs"]
mod op_list_custom_routing_endpoint_groups;
#[path = "global_accelerator/op_list_custom_routing_listeners.rs"]
mod op_list_custom_routing_listeners;
#[path = "global_accelerator/op_list_custom_routing_port_mappings.rs"]
mod op_list_custom_routing_port_mappings;
#[path = "global_accelerator/op_list_endpoint_groups.rs"]
mod op_list_endpoint_groups;
#[path = "global_accelerator/op_list_listeners.rs"]
mod op_list_listeners;
#[path = "global_accelerator/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_globalaccelerator::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_globalaccelerator::Client>("aws_sdk_globalaccelerator", context.max_body_bytes(), || {
        let config = aws_sdk_globalaccelerator::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_globalaccelerator::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeAccelerator" | "describe_accelerator" => true,
        "ListAccelerators" | "list_accelerators" => true,
        "ListByoipCidrs" | "list_byoip_cidrs" => true,
        "ListCrossAccountAttachments" | "list_cross_account_attachments" => true,
        "ListCustomRoutingAccelerators" | "list_custom_routing_accelerators" => true,
        "ListCustomRoutingEndpointGroups" | "list_custom_routing_endpoint_groups" => true,
        "ListCustomRoutingListeners" | "list_custom_routing_listeners" => true,
        "ListCustomRoutingPortMappings" | "list_custom_routing_port_mappings" => true,
        "ListEndpointGroups" | "list_endpoint_groups" => true,
        "ListListeners" | "list_listeners" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccelerator" | "describe_accelerator" => op_describe_accelerator::invoke(context, input).await,
        "ListAccelerators" | "list_accelerators" => op_list_accelerators::invoke(context, input).await,
        "ListByoipCidrs" | "list_byoip_cidrs" => op_list_byoip_cidrs::invoke(context, input).await,
        "ListCrossAccountAttachments" | "list_cross_account_attachments" => op_list_cross_account_attachments::invoke(context, input).await,
        "ListCustomRoutingAccelerators" | "list_custom_routing_accelerators" => op_list_custom_routing_accelerators::invoke(context, input).await,
        "ListCustomRoutingEndpointGroups" | "list_custom_routing_endpoint_groups" => op_list_custom_routing_endpoint_groups::invoke(context, input).await,
        "ListCustomRoutingListeners" | "list_custom_routing_listeners" => op_list_custom_routing_listeners::invoke(context, input).await,
        "ListCustomRoutingPortMappings" | "list_custom_routing_port_mappings" => op_list_custom_routing_port_mappings::invoke(context, input).await,
        "ListEndpointGroups" | "list_endpoint_groups" => op_list_endpoint_groups::invoke(context, input).await,
        "ListListeners" | "list_listeners" => op_list_listeners::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "global-accelerator"))),
    }
}
