use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ClaimDevice" | "claim_device" => true,
        "CreateChannel" | "create_channel" => true,
        "CreateChannelPlacementGroup" | "create_channel_placement_group" => true,
        "CreateCluster" | "create_cluster" => true,
        "CreateEventBridgeRuleTemplate" | "create_event_bridge_rule_template" => true,
        "CreateEventBridgeRuleTemplateGroup" | "create_event_bridge_rule_template_group" => true,
        "CreateInput" | "create_input" => true,
        "CreateInputSecurityGroup" | "create_input_security_group" => true,
        "CreateMultiplex" | "create_multiplex" => true,
        "CreateNetwork" | "create_network" => true,
        "CreateNode" | "create_node" => true,
        "CreateSdiSource" | "create_sdi_source" => true,
        "CreateSignalMap" | "create_signal_map" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ClaimDevice" | "claim_device" => op_claim_device::invoke(context, input).await,
        "CreateChannel" | "create_channel" => op_create_channel::invoke(context, input).await,
        "CreateChannelPlacementGroup" | "create_channel_placement_group" => op_create_channel_placement_group::invoke(context, input).await,
        "CreateCluster" | "create_cluster" => op_create_cluster::invoke(context, input).await,
        "CreateEventBridgeRuleTemplate" | "create_event_bridge_rule_template" => op_create_event_bridge_rule_template::invoke(context, input).await,
        "CreateEventBridgeRuleTemplateGroup" | "create_event_bridge_rule_template_group" => op_create_event_bridge_rule_template_group::invoke(context, input).await,
        "CreateInput" | "create_input" => op_create_input::invoke(context, input).await,
        "CreateInputSecurityGroup" | "create_input_security_group" => op_create_input_security_group::invoke(context, input).await,
        "CreateMultiplex" | "create_multiplex" => op_create_multiplex::invoke(context, input).await,
        "CreateNetwork" | "create_network" => op_create_network::invoke(context, input).await,
        "CreateNode" | "create_node" => op_create_node::invoke(context, input).await,
        "CreateSdiSource" | "create_sdi_source" => op_create_sdi_source::invoke(context, input).await,
        "CreateSignalMap" | "create_signal_map" => op_create_signal_map::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "medialive"))),
    }
}
