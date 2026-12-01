use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "emr_serverless/op_create_application.rs"]
mod op_create_application;
#[path = "emr_serverless/op_start_job_run.rs"]
mod op_start_job_run;
#[path = "emr_serverless/op_start_session.rs"]
mod op_start_session;
#[path = "emr_serverless/op_update_application.rs"]
mod op_update_application;

fn client(context: &Context) -> Result<aws_sdk_emrserverless::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_emrserverless::Client>("aws_sdk_emrserverless", context.max_body_bytes(), || {
        let config = aws_sdk_emrserverless::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_emrserverless::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateApplication" | "create_application" => true,
        "StartJobRun" | "start_job_run" => true,
        "StartSession" | "start_session" => true,
        "UpdateApplication" | "update_application" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => op_create_application::invoke(context, input).await,
        "StartJobRun" | "start_job_run" => op_start_job_run::invoke(context, input).await,
        "StartSession" | "start_session" => op_start_session::invoke(context, input).await,
        "UpdateApplication" | "update_application" => op_update_application::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "emr-serverless"))),
    }
}
