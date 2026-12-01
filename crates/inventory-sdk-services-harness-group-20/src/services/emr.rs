use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateSecurityConfiguration" | "create_security_configuration" => true,
        "CreateStudio" | "create_studio" => true,
        "CreateStudioSessionMapping" | "create_studio_session_mapping" => true,
        "RunJobFlow" | "run_job_flow" => true,
        "StartNotebookExecution" | "start_notebook_execution" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateSecurityConfiguration" | "create_security_configuration" => op_create_security_configuration::invoke(context, input).await,
        "CreateStudio" | "create_studio" => op_create_studio::invoke(context, input).await,
        "CreateStudioSessionMapping" | "create_studio_session_mapping" => op_create_studio_session_mapping::invoke(context, input).await,
        "RunJobFlow" | "run_job_flow" => op_run_job_flow::invoke(context, input).await,
        "StartNotebookExecution" | "start_notebook_execution" => op_start_notebook_execution::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "emr"))),
    }
}
