use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "auto_scaling_plans/op_create_scaling_plan.rs"]
mod op_create_scaling_plan;

fn client(context: &Context) -> Result<aws_sdk_autoscalingplans::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_autoscalingplans::Client>("aws_sdk_autoscalingplans", context.max_body_bytes(), || {
        let config = aws_sdk_autoscalingplans::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_autoscalingplans::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateScalingPlan" | "create_scaling_plan")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateScalingPlan" | "create_scaling_plan" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_scaling_plan::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "auto-scaling-plans"))),
    }
}
