use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "medialive/op_claim_device.rs"]
mod op_claim_device;
#[path = "medialive/op_create_channel.rs"]
mod op_create_channel;
#[path = "medialive/op_create_channel_placement_group.rs"]
mod op_create_channel_placement_group;
#[path = "medialive/op_create_cluster.rs"]
mod op_create_cluster;
#[path = "medialive/op_create_event_bridge_rule_template.rs"]
mod op_create_event_bridge_rule_template;
#[path = "medialive/op_create_event_bridge_rule_template_group.rs"]
mod op_create_event_bridge_rule_template_group;
#[path = "medialive/op_create_input.rs"]
mod op_create_input;
#[path = "medialive/op_create_input_security_group.rs"]
mod op_create_input_security_group;
#[path = "medialive/op_create_multiplex.rs"]
mod op_create_multiplex;
#[path = "medialive/op_create_network.rs"]
mod op_create_network;
#[path = "medialive/op_create_node.rs"]
mod op_create_node;
#[path = "medialive/op_create_sdi_source.rs"]
mod op_create_sdi_source;
#[path = "medialive/op_create_signal_map.rs"]
mod op_create_signal_map;

fn client(context: &Context) -> Result<aws_sdk_medialive::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_medialive::Client>("aws_sdk_medialive", context.max_body_bytes(), || {
        let config = aws_sdk_medialive::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_medialive::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ClaimDevice" | "claim_device" | "CreateChannel" | "create_channel" | "CreateChannelPlacementGroup" | "create_channel_placement_group" | "CreateCluster" | "create_cluster" | "CreateEventBridgeRuleTemplate" | "create_event_bridge_rule_template" | "CreateEventBridgeRuleTemplateGroup" | "create_event_bridge_rule_template_group" | "CreateInput" | "create_input" | "CreateInputSecurityGroup" | "create_input_security_group" | "CreateMultiplex" | "create_multiplex" | "CreateNetwork" | "create_network" | "CreateNode" | "create_node" | "CreateSdiSource" | "create_sdi_source" | "CreateSignalMap" | "create_signal_map")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ClaimDevice" | "claim_device" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_claim_device::invoke(context, input)); future.await }
        "CreateChannel" | "create_channel" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_channel::invoke(context, input)); future.await }
        "CreateChannelPlacementGroup" | "create_channel_placement_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_channel_placement_group::invoke(context, input)); future.await }
        "CreateCluster" | "create_cluster" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cluster::invoke(context, input)); future.await }
        "CreateEventBridgeRuleTemplate" | "create_event_bridge_rule_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_event_bridge_rule_template::invoke(context, input)); future.await }
        "CreateEventBridgeRuleTemplateGroup" | "create_event_bridge_rule_template_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_event_bridge_rule_template_group::invoke(context, input)); future.await }
        "CreateInput" | "create_input" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_input::invoke(context, input)); future.await }
        "CreateInputSecurityGroup" | "create_input_security_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_input_security_group::invoke(context, input)); future.await }
        "CreateMultiplex" | "create_multiplex" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_multiplex::invoke(context, input)); future.await }
        "CreateNetwork" | "create_network" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_network::invoke(context, input)); future.await }
        "CreateNode" | "create_node" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_node::invoke(context, input)); future.await }
        "CreateSdiSource" | "create_sdi_source" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_sdi_source::invoke(context, input)); future.await }
        "CreateSignalMap" | "create_signal_map" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_signal_map::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "medialive"))),
    }
}
