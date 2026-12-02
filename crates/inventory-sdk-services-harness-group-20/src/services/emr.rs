use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "emr/op_create_security_configuration.rs"]
mod op_create_security_configuration;
#[path = "emr/op_create_studio.rs"]
mod op_create_studio;
#[path = "emr/op_create_studio_session_mapping.rs"]
mod op_create_studio_session_mapping;
#[path = "emr/op_run_job_flow.rs"]
mod op_run_job_flow;
#[path = "emr/op_start_notebook_execution.rs"]
mod op_start_notebook_execution;

fn client(context: &Context) -> Result<aws_sdk_emr::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_emr::Client>("aws_sdk_emr", context.max_body_bytes(), || {
        let config = aws_sdk_emr::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_emr::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateSecurityConfiguration" | "create_security_configuration" | "CreateStudio" | "create_studio" | "CreateStudioSessionMapping" | "create_studio_session_mapping" | "RunJobFlow" | "run_job_flow" | "StartNotebookExecution" | "start_notebook_execution")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateSecurityConfiguration" | "create_security_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_security_configuration::invoke(context, input)); future.await }
        "CreateStudio" | "create_studio" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_studio::invoke(context, input)); future.await }
        "CreateStudioSessionMapping" | "create_studio_session_mapping" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_studio_session_mapping::invoke(context, input)); future.await }
        "RunJobFlow" | "run_job_flow" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_run_job_flow::invoke(context, input)); future.await }
        "StartNotebookExecution" | "start_notebook_execution" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_notebook_execution::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "emr"))),
    }
}
