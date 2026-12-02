use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListChannelPlacementGroups" | "list_channel_placement_groups" | "ListChannels" | "list_channels" | "ListCloudWatchAlarmTemplateGroups" | "list_cloud_watch_alarm_template_groups" | "ListCloudWatchAlarmTemplates" | "list_cloud_watch_alarm_templates" | "ListClusters" | "list_clusters" | "ListEventBridgeRuleTemplateGroups" | "list_event_bridge_rule_template_groups" | "ListEventBridgeRuleTemplates" | "list_event_bridge_rule_templates" | "ListInputDevices" | "list_input_devices" | "ListInputSecurityGroups" | "list_input_security_groups" | "ListInputs" | "list_inputs" | "ListMultiplexes" | "list_multiplexes" | "ListNetworks" | "list_networks" | "ListNodes" | "list_nodes" | "ListSdiSources" | "list_sdi_sources" | "ListSignalMaps" | "list_signal_maps")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListChannelPlacementGroups" | "list_channel_placement_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_channel_placement_groups::invoke(context, input)); future.await }
        "ListChannels" | "list_channels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_channels::invoke(context, input)); future.await }
        "ListCloudWatchAlarmTemplateGroups" | "list_cloud_watch_alarm_template_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cloud_watch_alarm_template_groups::invoke(context, input)); future.await }
        "ListCloudWatchAlarmTemplates" | "list_cloud_watch_alarm_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cloud_watch_alarm_templates::invoke(context, input)); future.await }
        "ListClusters" | "list_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_clusters::invoke(context, input)); future.await }
        "ListEventBridgeRuleTemplateGroups" | "list_event_bridge_rule_template_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_bridge_rule_template_groups::invoke(context, input)); future.await }
        "ListEventBridgeRuleTemplates" | "list_event_bridge_rule_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_bridge_rule_templates::invoke(context, input)); future.await }
        "ListInputDevices" | "list_input_devices" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_input_devices::invoke(context, input)); future.await }
        "ListInputSecurityGroups" | "list_input_security_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_input_security_groups::invoke(context, input)); future.await }
        "ListInputs" | "list_inputs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_inputs::invoke(context, input)); future.await }
        "ListMultiplexes" | "list_multiplexes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_multiplexes::invoke(context, input)); future.await }
        "ListNetworks" | "list_networks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_networks::invoke(context, input)); future.await }
        "ListNodes" | "list_nodes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_nodes::invoke(context, input)); future.await }
        "ListSdiSources" | "list_sdi_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_sdi_sources::invoke(context, input)); future.await }
        "ListSignalMaps" | "list_signal_maps" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_signal_maps::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "medialive"))),
    }
}
