use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "comprehendmedical/op_start_entities_detection_v2_job.rs"]
mod op_start_entities_detection_v2_job;
#[path = "comprehendmedical/op_start_phi_detection_job.rs"]
mod op_start_phi_detection_job;

fn client(context: &Context) -> Result<aws_sdk_comprehendmedical::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_comprehendmedical::Client>("aws_sdk_comprehendmedical", context.max_body_bytes(), || {
        let config = aws_sdk_comprehendmedical::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_comprehendmedical::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "StartEntitiesDetectionV2Job" | "start_entities_detection_v2_job" | "StartPHIDetectionJob" | "start_phi_detection_job")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "StartEntitiesDetectionV2Job" | "start_entities_detection_v2_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_entities_detection_v2_job::invoke(context, input)); future.await }
        "StartPHIDetectionJob" | "start_phi_detection_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_phi_detection_job::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "comprehendmedical"))),
    }
}
