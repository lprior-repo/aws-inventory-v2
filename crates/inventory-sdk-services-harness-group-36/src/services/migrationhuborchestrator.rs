use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "migrationhuborchestrator/op_create_workflow.rs"]
mod op_create_workflow;

fn client(context: &Context) -> Result<aws_sdk_migrationhuborchestrator::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_migrationhuborchestrator::Client>("aws_sdk_migrationhuborchestrator", context.max_body_bytes(), || {
        let config = aws_sdk_migrationhuborchestrator::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_migrationhuborchestrator::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateWorkflow" | "create_workflow" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateWorkflow" | "create_workflow" => op_create_workflow::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "migrationhuborchestrator"))),
    }
}
