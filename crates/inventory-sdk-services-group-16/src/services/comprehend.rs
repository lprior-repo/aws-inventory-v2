use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "comprehend/op_describe_dataset.rs"]
mod op_describe_dataset;
#[path = "comprehend/op_describe_endpoint.rs"]
mod op_describe_endpoint;
#[path = "comprehend/op_describe_flywheel.rs"]
mod op_describe_flywheel;
#[path = "comprehend/op_list_datasets.rs"]
mod op_list_datasets;
#[path = "comprehend/op_list_document_classification_jobs.rs"]
mod op_list_document_classification_jobs;
#[path = "comprehend/op_list_document_classifiers.rs"]
mod op_list_document_classifiers;
#[path = "comprehend/op_list_dominant_language_detection_jobs.rs"]
mod op_list_dominant_language_detection_jobs;
#[path = "comprehend/op_list_endpoints.rs"]
mod op_list_endpoints;
#[path = "comprehend/op_list_entities_detection_jobs.rs"]
mod op_list_entities_detection_jobs;
#[path = "comprehend/op_list_entity_recognizers.rs"]
mod op_list_entity_recognizers;
#[path = "comprehend/op_list_events_detection_jobs.rs"]
mod op_list_events_detection_jobs;
#[path = "comprehend/op_list_flywheels.rs"]
mod op_list_flywheels;
#[path = "comprehend/op_list_key_phrases_detection_jobs.rs"]
mod op_list_key_phrases_detection_jobs;
#[path = "comprehend/op_list_pii_entities_detection_jobs.rs"]
mod op_list_pii_entities_detection_jobs;
#[path = "comprehend/op_list_sentiment_detection_jobs.rs"]
mod op_list_sentiment_detection_jobs;
#[path = "comprehend/op_list_targeted_sentiment_detection_jobs.rs"]
mod op_list_targeted_sentiment_detection_jobs;
#[path = "comprehend/op_list_topics_detection_jobs.rs"]
mod op_list_topics_detection_jobs;

fn client(context: &Context) -> Result<aws_sdk_comprehend::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_comprehend::Client>("aws_sdk_comprehend", context.max_body_bytes(), || {
        let config = aws_sdk_comprehend::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_comprehend::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeDataset" | "describe_dataset" | "DescribeEndpoint" | "describe_endpoint" | "DescribeFlywheel" | "describe_flywheel" | "ListDatasets" | "list_datasets" | "ListDocumentClassificationJobs" | "list_document_classification_jobs" | "ListDocumentClassifiers" | "list_document_classifiers" | "ListDominantLanguageDetectionJobs" | "list_dominant_language_detection_jobs" | "ListEndpoints" | "list_endpoints" | "ListEntitiesDetectionJobs" | "list_entities_detection_jobs" | "ListEntityRecognizers" | "list_entity_recognizers" | "ListEventsDetectionJobs" | "list_events_detection_jobs" | "ListFlywheels" | "list_flywheels" | "ListKeyPhrasesDetectionJobs" | "list_key_phrases_detection_jobs" | "ListPiiEntitiesDetectionJobs" | "list_pii_entities_detection_jobs" | "ListSentimentDetectionJobs" | "list_sentiment_detection_jobs" | "ListTargetedSentimentDetectionJobs" | "list_targeted_sentiment_detection_jobs" | "ListTopicsDetectionJobs" | "list_topics_detection_jobs")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDataset" | "describe_dataset" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_dataset::invoke(context, input)); future.await }
        "DescribeEndpoint" | "describe_endpoint" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_endpoint::invoke(context, input)); future.await }
        "DescribeFlywheel" | "describe_flywheel" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_flywheel::invoke(context, input)); future.await }
        "ListDatasets" | "list_datasets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_datasets::invoke(context, input)); future.await }
        "ListDocumentClassificationJobs" | "list_document_classification_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_document_classification_jobs::invoke(context, input)); future.await }
        "ListDocumentClassifiers" | "list_document_classifiers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_document_classifiers::invoke(context, input)); future.await }
        "ListDominantLanguageDetectionJobs" | "list_dominant_language_detection_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dominant_language_detection_jobs::invoke(context, input)); future.await }
        "ListEndpoints" | "list_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_endpoints::invoke(context, input)); future.await }
        "ListEntitiesDetectionJobs" | "list_entities_detection_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_entities_detection_jobs::invoke(context, input)); future.await }
        "ListEntityRecognizers" | "list_entity_recognizers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_entity_recognizers::invoke(context, input)); future.await }
        "ListEventsDetectionJobs" | "list_events_detection_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_events_detection_jobs::invoke(context, input)); future.await }
        "ListFlywheels" | "list_flywheels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_flywheels::invoke(context, input)); future.await }
        "ListKeyPhrasesDetectionJobs" | "list_key_phrases_detection_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_key_phrases_detection_jobs::invoke(context, input)); future.await }
        "ListPiiEntitiesDetectionJobs" | "list_pii_entities_detection_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_pii_entities_detection_jobs::invoke(context, input)); future.await }
        "ListSentimentDetectionJobs" | "list_sentiment_detection_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_sentiment_detection_jobs::invoke(context, input)); future.await }
        "ListTargetedSentimentDetectionJobs" | "list_targeted_sentiment_detection_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_targeted_sentiment_detection_jobs::invoke(context, input)); future.await }
        "ListTopicsDetectionJobs" | "list_topics_detection_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_topics_detection_jobs::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "comprehend"))),
    }
}
