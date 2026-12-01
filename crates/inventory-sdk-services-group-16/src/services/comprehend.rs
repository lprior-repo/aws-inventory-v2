use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeDataset" | "describe_dataset" => true,
        "DescribeEndpoint" | "describe_endpoint" => true,
        "DescribeFlywheel" | "describe_flywheel" => true,
        "ListDatasets" | "list_datasets" => true,
        "ListDocumentClassificationJobs" | "list_document_classification_jobs" => true,
        "ListDocumentClassifiers" | "list_document_classifiers" => true,
        "ListDominantLanguageDetectionJobs" | "list_dominant_language_detection_jobs" => true,
        "ListEndpoints" | "list_endpoints" => true,
        "ListEntitiesDetectionJobs" | "list_entities_detection_jobs" => true,
        "ListEntityRecognizers" | "list_entity_recognizers" => true,
        "ListEventsDetectionJobs" | "list_events_detection_jobs" => true,
        "ListFlywheels" | "list_flywheels" => true,
        "ListKeyPhrasesDetectionJobs" | "list_key_phrases_detection_jobs" => true,
        "ListPiiEntitiesDetectionJobs" | "list_pii_entities_detection_jobs" => true,
        "ListSentimentDetectionJobs" | "list_sentiment_detection_jobs" => true,
        "ListTargetedSentimentDetectionJobs" | "list_targeted_sentiment_detection_jobs" => true,
        "ListTopicsDetectionJobs" | "list_topics_detection_jobs" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDataset" | "describe_dataset" => op_describe_dataset::invoke(context, input).await,
        "DescribeEndpoint" | "describe_endpoint" => op_describe_endpoint::invoke(context, input).await,
        "DescribeFlywheel" | "describe_flywheel" => op_describe_flywheel::invoke(context, input).await,
        "ListDatasets" | "list_datasets" => op_list_datasets::invoke(context, input).await,
        "ListDocumentClassificationJobs" | "list_document_classification_jobs" => op_list_document_classification_jobs::invoke(context, input).await,
        "ListDocumentClassifiers" | "list_document_classifiers" => op_list_document_classifiers::invoke(context, input).await,
        "ListDominantLanguageDetectionJobs" | "list_dominant_language_detection_jobs" => op_list_dominant_language_detection_jobs::invoke(context, input).await,
        "ListEndpoints" | "list_endpoints" => op_list_endpoints::invoke(context, input).await,
        "ListEntitiesDetectionJobs" | "list_entities_detection_jobs" => op_list_entities_detection_jobs::invoke(context, input).await,
        "ListEntityRecognizers" | "list_entity_recognizers" => op_list_entity_recognizers::invoke(context, input).await,
        "ListEventsDetectionJobs" | "list_events_detection_jobs" => op_list_events_detection_jobs::invoke(context, input).await,
        "ListFlywheels" | "list_flywheels" => op_list_flywheels::invoke(context, input).await,
        "ListKeyPhrasesDetectionJobs" | "list_key_phrases_detection_jobs" => op_list_key_phrases_detection_jobs::invoke(context, input).await,
        "ListPiiEntitiesDetectionJobs" | "list_pii_entities_detection_jobs" => op_list_pii_entities_detection_jobs::invoke(context, input).await,
        "ListSentimentDetectionJobs" | "list_sentiment_detection_jobs" => op_list_sentiment_detection_jobs::invoke(context, input).await,
        "ListTargetedSentimentDetectionJobs" | "list_targeted_sentiment_detection_jobs" => op_list_targeted_sentiment_detection_jobs::invoke(context, input).await,
        "ListTopicsDetectionJobs" | "list_topics_detection_jobs" => op_list_topics_detection_jobs::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "comprehend"))),
    }
}
