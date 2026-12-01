use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "omics/op_create_run_cache.rs"]
mod op_create_run_cache;
#[path = "omics/op_create_run_group.rs"]
mod op_create_run_group;
#[path = "omics/op_create_workflow.rs"]
mod op_create_workflow;
#[path = "omics/op_create_workflow_version.rs"]
mod op_create_workflow_version;

fn client(context: &Context) -> Result<aws_sdk_omics::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_omics::Client>("aws_sdk_omics", context.max_body_bytes(), || {
        let config = aws_sdk_omics::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_omics::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateRunCache" | "create_run_cache" => true,
        "CreateRunGroup" | "create_run_group" => true,
        "CreateWorkflow" | "create_workflow" => true,
        "CreateWorkflowVersion" | "create_workflow_version" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateRunCache" | "create_run_cache" => op_create_run_cache::invoke(context, input).await,
        "CreateRunGroup" | "create_run_group" => op_create_run_group::invoke(context, input).await,
        "CreateWorkflow" | "create_workflow" => op_create_workflow::invoke(context, input).await,
        "CreateWorkflowVersion" | "create_workflow_version" => op_create_workflow_version::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "omics"))),
    }
}
