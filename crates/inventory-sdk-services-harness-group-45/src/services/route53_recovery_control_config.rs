use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "route53_recovery_control_config/op_create_cluster.rs"]
mod op_create_cluster;
#[path = "route53_recovery_control_config/op_create_control_panel.rs"]
mod op_create_control_panel;
#[path = "route53_recovery_control_config/op_create_routing_control.rs"]
mod op_create_routing_control;
#[path = "route53_recovery_control_config/op_create_safety_rule.rs"]
mod op_create_safety_rule;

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
    matches!(operation, "CreateCluster" | "create_cluster" | "CreateControlPanel" | "create_control_panel" | "CreateRoutingControl" | "create_routing_control" | "CreateSafetyRule" | "create_safety_rule")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCluster" | "create_cluster" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cluster::invoke(context, input)); future.await }
        "CreateControlPanel" | "create_control_panel" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_control_panel::invoke(context, input)); future.await }
        "CreateRoutingControl" | "create_routing_control" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_routing_control::invoke(context, input)); future.await }
        "CreateSafetyRule" | "create_safety_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_safety_rule::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route53-recovery-control-config"))),
    }
}
