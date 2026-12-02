use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "auto_scaling/op_create_auto_scaling_group.rs"]
mod op_create_auto_scaling_group;
#[path = "auto_scaling/op_put_scaling_policy.rs"]
mod op_put_scaling_policy;

fn client(context: &Context) -> Result<aws_sdk_autoscaling::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_autoscaling::Client>("aws_sdk_autoscaling", context.max_body_bytes(), || {
        let config = aws_sdk_autoscaling::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_autoscaling::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateAutoScalingGroup" | "create_auto_scaling_group" | "PutScalingPolicy" | "put_scaling_policy")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAutoScalingGroup" | "create_auto_scaling_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_auto_scaling_group::invoke(context, input)); future.await }
        "PutScalingPolicy" | "put_scaling_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_scaling_policy::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "auto-scaling"))),
    }
}
