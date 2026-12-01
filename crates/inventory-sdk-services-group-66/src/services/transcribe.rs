use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "transcribe/op_describe_language_model.rs"]
mod op_describe_language_model;
#[path = "transcribe/op_get_call_analytics_category.rs"]
mod op_get_call_analytics_category;
#[path = "transcribe/op_list_call_analytics_categories.rs"]
mod op_list_call_analytics_categories;
#[path = "transcribe/op_list_call_analytics_jobs.rs"]
mod op_list_call_analytics_jobs;
#[path = "transcribe/op_list_language_models.rs"]
mod op_list_language_models;
#[path = "transcribe/op_list_medical_scribe_jobs.rs"]
mod op_list_medical_scribe_jobs;
#[path = "transcribe/op_list_medical_transcription_jobs.rs"]
mod op_list_medical_transcription_jobs;
#[path = "transcribe/op_list_medical_vocabularies.rs"]
mod op_list_medical_vocabularies;
#[path = "transcribe/op_list_transcription_jobs.rs"]
mod op_list_transcription_jobs;
#[path = "transcribe/op_list_vocabularies.rs"]
mod op_list_vocabularies;
#[path = "transcribe/op_list_vocabulary_filters.rs"]
mod op_list_vocabulary_filters;

fn client(context: &Context) -> Result<aws_sdk_transcribe::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_transcribe::Client>("aws_sdk_transcribe", context.max_body_bytes(), || {
        let config = aws_sdk_transcribe::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_transcribe::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeLanguageModel" | "describe_language_model" => true,
        "GetCallAnalyticsCategory" | "get_call_analytics_category" => true,
        "ListCallAnalyticsCategories" | "list_call_analytics_categories" => true,
        "ListCallAnalyticsJobs" | "list_call_analytics_jobs" => true,
        "ListLanguageModels" | "list_language_models" => true,
        "ListMedicalScribeJobs" | "list_medical_scribe_jobs" => true,
        "ListMedicalTranscriptionJobs" | "list_medical_transcription_jobs" => true,
        "ListMedicalVocabularies" | "list_medical_vocabularies" => true,
        "ListTranscriptionJobs" | "list_transcription_jobs" => true,
        "ListVocabularies" | "list_vocabularies" => true,
        "ListVocabularyFilters" | "list_vocabulary_filters" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeLanguageModel" | "describe_language_model" => op_describe_language_model::invoke(context, input).await,
        "GetCallAnalyticsCategory" | "get_call_analytics_category" => op_get_call_analytics_category::invoke(context, input).await,
        "ListCallAnalyticsCategories" | "list_call_analytics_categories" => op_list_call_analytics_categories::invoke(context, input).await,
        "ListCallAnalyticsJobs" | "list_call_analytics_jobs" => op_list_call_analytics_jobs::invoke(context, input).await,
        "ListLanguageModels" | "list_language_models" => op_list_language_models::invoke(context, input).await,
        "ListMedicalScribeJobs" | "list_medical_scribe_jobs" => op_list_medical_scribe_jobs::invoke(context, input).await,
        "ListMedicalTranscriptionJobs" | "list_medical_transcription_jobs" => op_list_medical_transcription_jobs::invoke(context, input).await,
        "ListMedicalVocabularies" | "list_medical_vocabularies" => op_list_medical_vocabularies::invoke(context, input).await,
        "ListTranscriptionJobs" | "list_transcription_jobs" => op_list_transcription_jobs::invoke(context, input).await,
        "ListVocabularies" | "list_vocabularies" => op_list_vocabularies::invoke(context, input).await,
        "ListVocabularyFilters" | "list_vocabulary_filters" => op_list_vocabulary_filters::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "transcribe"))),
    }
}
