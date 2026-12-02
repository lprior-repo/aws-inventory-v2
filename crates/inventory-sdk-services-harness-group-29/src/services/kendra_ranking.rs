use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "kendra_ranking/op_create_rescore_execution_plan.rs"]
mod op_create_rescore_execution_plan;

fn client(context: &Context) -> Result<aws_sdk_kendraranking::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_kendraranking::Client>("aws_sdk_kendraranking", context.max_body_bytes(), || {
        let config = aws_sdk_kendraranking::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_kendraranking::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateRescoreExecutionPlan" | "create_rescore_execution_plan")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateRescoreExecutionPlan" | "create_rescore_execution_plan" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_rescore_execution_plan::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kendra-ranking"))),
    }
}
