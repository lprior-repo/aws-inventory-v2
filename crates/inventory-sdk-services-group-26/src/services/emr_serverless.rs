use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "emr_serverless/op_list_applications.rs"]
mod op_list_applications;
#[path = "emr_serverless/op_list_job_runs.rs"]
mod op_list_job_runs;
#[path = "emr_serverless/op_list_sessions.rs"]
mod op_list_sessions;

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
    matches!(operation, "ListApplications" | "list_applications" | "ListJobRuns" | "list_job_runs" | "ListSessions" | "list_sessions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApplications" | "list_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_applications::invoke(context, input)); future.await }
        "ListJobRuns" | "list_job_runs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_job_runs::invoke(context, input)); future.await }
        "ListSessions" | "list_sessions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_sessions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "emr-serverless"))),
    }
}
