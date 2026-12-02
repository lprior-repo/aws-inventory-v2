use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "iot_jobs_data_plane/op_start_next_pending_job_execution.rs"]
mod op_start_next_pending_job_execution;

fn client(context: &Context) -> Result<aws_sdk_iotjobsdataplane::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_iotjobsdataplane::Client>("aws_sdk_iotjobsdataplane", context.max_body_bytes(), || {
        let config = aws_sdk_iotjobsdataplane::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_iotjobsdataplane::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "StartNextPendingJobExecution" | "start_next_pending_job_execution")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "StartNextPendingJobExecution" | "start_next_pending_job_execution" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_next_pending_job_execution::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iot-jobs-data-plane"))),
    }
}
