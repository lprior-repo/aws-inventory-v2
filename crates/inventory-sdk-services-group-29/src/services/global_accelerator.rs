use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeAccelerator" | "describe_accelerator" | "ListAccelerators" | "list_accelerators" | "ListByoipCidrs" | "list_byoip_cidrs" | "ListCrossAccountAttachments" | "list_cross_account_attachments" | "ListCustomRoutingAccelerators" | "list_custom_routing_accelerators" | "ListCustomRoutingEndpointGroups" | "list_custom_routing_endpoint_groups" | "ListCustomRoutingListeners" | "list_custom_routing_listeners" | "ListCustomRoutingPortMappings" | "list_custom_routing_port_mappings" | "ListEndpointGroups" | "list_endpoint_groups" | "ListListeners" | "list_listeners" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccelerator" | "describe_accelerator" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_accelerator::invoke(context, input)); future.await }
        "ListAccelerators" | "list_accelerators" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_accelerators::invoke(context, input)); future.await }
        "ListByoipCidrs" | "list_byoip_cidrs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_byoip_cidrs::invoke(context, input)); future.await }
        "ListCrossAccountAttachments" | "list_cross_account_attachments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cross_account_attachments::invoke(context, input)); future.await }
        "ListCustomRoutingAccelerators" | "list_custom_routing_accelerators" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_routing_accelerators::invoke(context, input)); future.await }
        "ListCustomRoutingEndpointGroups" | "list_custom_routing_endpoint_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_routing_endpoint_groups::invoke(context, input)); future.await }
        "ListCustomRoutingListeners" | "list_custom_routing_listeners" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_routing_listeners::invoke(context, input)); future.await }
        "ListCustomRoutingPortMappings" | "list_custom_routing_port_mappings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_routing_port_mappings::invoke(context, input)); future.await }
        "ListEndpointGroups" | "list_endpoint_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_endpoint_groups::invoke(context, input)); future.await }
        "ListListeners" | "list_listeners" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_listeners::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "global-accelerator"))),
    }
}
