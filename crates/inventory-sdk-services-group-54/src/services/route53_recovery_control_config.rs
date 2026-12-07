use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_list_clusters;
mod op_list_control_panels;
mod op_list_routing_controls;
mod op_list_safety_rules;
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
    matches!(operation, "ListClusters" | "list_clusters" | "ListControlPanels" | "list_control_panels" | "ListRoutingControls" | "list_routing_controls" | "ListSafetyRules" | "list_safety_rules" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListClusters" | "list_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_clusters::invoke(context, input)); future.await }
        "ListControlPanels" | "list_control_panels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_control_panels::invoke(context, input)); future.await }
        "ListRoutingControls" | "list_routing_controls" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_routing_controls::invoke(context, input)); future.await }
        "ListSafetyRules" | "list_safety_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_safety_rules::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route53-recovery-control-config"))),
    }
}
