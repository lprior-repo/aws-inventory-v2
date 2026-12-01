use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeDetector" | "describe_detector" => true,
        "GetBatchImportJobs" | "get_batch_import_jobs" => true,
        "GetBatchPredictionJobs" | "get_batch_prediction_jobs" => true,
        "GetDetectors" | "get_detectors" => true,
        "GetEntityTypes" | "get_entity_types" => true,
        "GetEventTypes" | "get_event_types" => true,
        "GetLabels" | "get_labels" => true,
        "GetListsMetadata" | "get_lists_metadata" => true,
        "GetModels" | "get_models" => true,
        "GetOutcomes" | "get_outcomes" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDetector" | "describe_detector" => op_describe_detector::invoke(context, input).await,
        "GetBatchImportJobs" | "get_batch_import_jobs" => op_get_batch_import_jobs::invoke(context, input).await,
        "GetBatchPredictionJobs" | "get_batch_prediction_jobs" => op_get_batch_prediction_jobs::invoke(context, input).await,
        "GetDetectors" | "get_detectors" => op_get_detectors::invoke(context, input).await,
        "GetEntityTypes" | "get_entity_types" => op_get_entity_types::invoke(context, input).await,
        "GetEventTypes" | "get_event_types" => op_get_event_types::invoke(context, input).await,
        "GetLabels" | "get_labels" => op_get_labels::invoke(context, input).await,
        "GetListsMetadata" | "get_lists_metadata" => op_get_lists_metadata::invoke(context, input).await,
        "GetModels" | "get_models" => op_get_models::invoke(context, input).await,
        "GetOutcomes" | "get_outcomes" => op_get_outcomes::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "frauddetector"))),
    }
}
