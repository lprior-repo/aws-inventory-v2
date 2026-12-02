use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateApplication" | "create_application" | "StartJobRun" | "start_job_run" | "StartSession" | "start_session" | "UpdateApplication" | "update_application")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_application::invoke(context, input)); future.await }
        "StartJobRun" | "start_job_run" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_job_run::invoke(context, input)); future.await }
        "StartSession" | "start_session" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_session::invoke(context, input)); future.await }
        "UpdateApplication" | "update_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_update_application::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "emr-serverless"))),
    }
}
