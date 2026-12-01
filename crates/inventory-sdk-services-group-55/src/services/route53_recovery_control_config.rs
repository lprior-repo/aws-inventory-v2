use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "route53_recovery_control_config/op_list_clusters.rs"]
mod op_list_clusters;
#[path = "route53_recovery_control_config/op_list_control_panels.rs"]
mod op_list_control_panels;
#[path = "route53_recovery_control_config/op_list_routing_controls.rs"]
mod op_list_routing_controls;
#[path = "route53_recovery_control_config/op_list_safety_rules.rs"]
mod op_list_safety_rules;
#[path = "route53_recovery_control_config/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_route53recoverycontrolconfig::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_route53recoverycontrolconfig::Client>("aws_sdk_route53recoverycontrolconfig", context.max_body_bytes(), || {
        let config = aws_sdk_route53recoverycontrolconfig::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_route53recoverycontrolconfig::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListClusters" | "list_clusters" => true,
        "ListControlPanels" | "list_control_panels" => true,
        "ListRoutingControls" | "list_routing_controls" => true,
        "ListSafetyRules" | "list_safety_rules" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListClusters" | "list_clusters" => op_list_clusters::invoke(context, input).await,
        "ListControlPanels" | "list_control_panels" => op_list_control_panels::invoke(context, input).await,
        "ListRoutingControls" | "list_routing_controls" => op_list_routing_controls::invoke(context, input).await,
        "ListSafetyRules" | "list_safety_rules" => op_list_safety_rules::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route53-recovery-control-config"))),
    }
}
