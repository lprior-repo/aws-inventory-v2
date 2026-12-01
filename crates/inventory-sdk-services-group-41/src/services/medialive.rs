use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "medialive/op_list_channel_placement_groups.rs"]
mod op_list_channel_placement_groups;
#[path = "medialive/op_list_channels.rs"]
mod op_list_channels;
#[path = "medialive/op_list_cloud_watch_alarm_template_groups.rs"]
mod op_list_cloud_watch_alarm_template_groups;
#[path = "medialive/op_list_cloud_watch_alarm_templates.rs"]
mod op_list_cloud_watch_alarm_templates;
#[path = "medialive/op_list_clusters.rs"]
mod op_list_clusters;
#[path = "medialive/op_list_event_bridge_rule_template_groups.rs"]
mod op_list_event_bridge_rule_template_groups;
#[path = "medialive/op_list_event_bridge_rule_templates.rs"]
mod op_list_event_bridge_rule_templates;
#[path = "medialive/op_list_input_devices.rs"]
mod op_list_input_devices;
#[path = "medialive/op_list_input_security_groups.rs"]
mod op_list_input_security_groups;
#[path = "medialive/op_list_inputs.rs"]
mod op_list_inputs;
#[path = "medialive/op_list_multiplexes.rs"]
mod op_list_multiplexes;
#[path = "medialive/op_list_networks.rs"]
mod op_list_networks;
#[path = "medialive/op_list_nodes.rs"]
mod op_list_nodes;
#[path = "medialive/op_list_sdi_sources.rs"]
mod op_list_sdi_sources;
#[path = "medialive/op_list_signal_maps.rs"]
mod op_list_signal_maps;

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
        "ListChannelPlacementGroups" | "list_channel_placement_groups" => true,
        "ListChannels" | "list_channels" => true,
        "ListCloudWatchAlarmTemplateGroups" | "list_cloud_watch_alarm_template_groups" => true,
        "ListCloudWatchAlarmTemplates" | "list_cloud_watch_alarm_templates" => true,
        "ListClusters" | "list_clusters" => true,
        "ListEventBridgeRuleTemplateGroups" | "list_event_bridge_rule_template_groups" => true,
        "ListEventBridgeRuleTemplates" | "list_event_bridge_rule_templates" => true,
        "ListInputDevices" | "list_input_devices" => true,
        "ListInputSecurityGroups" | "list_input_security_groups" => true,
        "ListInputs" | "list_inputs" => true,
        "ListMultiplexes" | "list_multiplexes" => true,
        "ListNetworks" | "list_networks" => true,
        "ListNodes" | "list_nodes" => true,
        "ListSdiSources" | "list_sdi_sources" => true,
        "ListSignalMaps" | "list_signal_maps" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListChannelPlacementGroups" | "list_channel_placement_groups" => op_list_channel_placement_groups::invoke(context, input).await,
        "ListChannels" | "list_channels" => op_list_channels::invoke(context, input).await,
        "ListCloudWatchAlarmTemplateGroups" | "list_cloud_watch_alarm_template_groups" => op_list_cloud_watch_alarm_template_groups::invoke(context, input).await,
        "ListCloudWatchAlarmTemplates" | "list_cloud_watch_alarm_templates" => op_list_cloud_watch_alarm_templates::invoke(context, input).await,
        "ListClusters" | "list_clusters" => op_list_clusters::invoke(context, input).await,
        "ListEventBridgeRuleTemplateGroups" | "list_event_bridge_rule_template_groups" => op_list_event_bridge_rule_template_groups::invoke(context, input).await,
        "ListEventBridgeRuleTemplates" | "list_event_bridge_rule_templates" => op_list_event_bridge_rule_templates::invoke(context, input).await,
        "ListInputDevices" | "list_input_devices" => op_list_input_devices::invoke(context, input).await,
        "ListInputSecurityGroups" | "list_input_security_groups" => op_list_input_security_groups::invoke(context, input).await,
        "ListInputs" | "list_inputs" => op_list_inputs::invoke(context, input).await,
        "ListMultiplexes" | "list_multiplexes" => op_list_multiplexes::invoke(context, input).await,
        "ListNetworks" | "list_networks" => op_list_networks::invoke(context, input).await,
        "ListNodes" | "list_nodes" => op_list_nodes::invoke(context, input).await,
        "ListSdiSources" | "list_sdi_sources" => op_list_sdi_sources::invoke(context, input).await,
        "ListSignalMaps" | "list_signal_maps" => op_list_signal_maps::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "medialive"))),
    }
}
