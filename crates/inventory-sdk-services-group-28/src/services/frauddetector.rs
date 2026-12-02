use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "frauddetector/op_describe_detector.rs"]
mod op_describe_detector;
#[path = "frauddetector/op_get_batch_import_jobs.rs"]
mod op_get_batch_import_jobs;
#[path = "frauddetector/op_get_batch_prediction_jobs.rs"]
mod op_get_batch_prediction_jobs;
#[path = "frauddetector/op_get_detectors.rs"]
mod op_get_detectors;
#[path = "frauddetector/op_get_entity_types.rs"]
mod op_get_entity_types;
#[path = "frauddetector/op_get_event_types.rs"]
mod op_get_event_types;
#[path = "frauddetector/op_get_labels.rs"]
mod op_get_labels;
#[path = "frauddetector/op_get_lists_metadata.rs"]
mod op_get_lists_metadata;
#[path = "frauddetector/op_get_models.rs"]
mod op_get_models;
#[path = "frauddetector/op_get_outcomes.rs"]
mod op_get_outcomes;

fn client(context: &Context) -> Result<aws_sdk_frauddetector::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_frauddetector::Client>("aws_sdk_frauddetector", context.max_body_bytes(), || {
        let config = aws_sdk_frauddetector::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_frauddetector::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeDetector" | "describe_detector" | "GetBatchImportJobs" | "get_batch_import_jobs" | "GetBatchPredictionJobs" | "get_batch_prediction_jobs" | "GetDetectors" | "get_detectors" | "GetEntityTypes" | "get_entity_types" | "GetEventTypes" | "get_event_types" | "GetLabels" | "get_labels" | "GetListsMetadata" | "get_lists_metadata" | "GetModels" | "get_models" | "GetOutcomes" | "get_outcomes")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDetector" | "describe_detector" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_detector::invoke(context, input)); future.await }
        "GetBatchImportJobs" | "get_batch_import_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_batch_import_jobs::invoke(context, input)); future.await }
        "GetBatchPredictionJobs" | "get_batch_prediction_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_batch_prediction_jobs::invoke(context, input)); future.await }
        "GetDetectors" | "get_detectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_detectors::invoke(context, input)); future.await }
        "GetEntityTypes" | "get_entity_types" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_entity_types::invoke(context, input)); future.await }
        "GetEventTypes" | "get_event_types" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_event_types::invoke(context, input)); future.await }
        "GetLabels" | "get_labels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_labels::invoke(context, input)); future.await }
        "GetListsMetadata" | "get_lists_metadata" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_lists_metadata::invoke(context, input)); future.await }
        "GetModels" | "get_models" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_models::invoke(context, input)); future.await }
        "GetOutcomes" | "get_outcomes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_outcomes::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "frauddetector"))),
    }
}
