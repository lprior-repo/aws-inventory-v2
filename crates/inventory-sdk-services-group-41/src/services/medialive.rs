use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_list_channel_placement_groups;
mod op_list_channels;
mod op_list_cloud_watch_alarm_template_groups;
mod op_list_cloud_watch_alarm_templates;
mod op_list_clusters;
mod op_list_event_bridge_rule_template_groups;
mod op_list_event_bridge_rule_templates;
mod op_list_input_devices;
mod op_list_input_security_groups;
mod op_list_inputs;
mod op_list_multiplexes;
mod op_list_networks;
mod op_list_nodes;
mod op_list_sdi_sources;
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
