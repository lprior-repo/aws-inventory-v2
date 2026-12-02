use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeLanguageModel" | "describe_language_model" | "GetCallAnalyticsCategory" | "get_call_analytics_category" | "ListCallAnalyticsCategories" | "list_call_analytics_categories" | "ListCallAnalyticsJobs" | "list_call_analytics_jobs" | "ListLanguageModels" | "list_language_models" | "ListMedicalScribeJobs" | "list_medical_scribe_jobs" | "ListMedicalTranscriptionJobs" | "list_medical_transcription_jobs" | "ListMedicalVocabularies" | "list_medical_vocabularies" | "ListTranscriptionJobs" | "list_transcription_jobs" | "ListVocabularies" | "list_vocabularies" | "ListVocabularyFilters" | "list_vocabulary_filters")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeLanguageModel" | "describe_language_model" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_language_model::invoke(context, input)); future.await }
        "GetCallAnalyticsCategory" | "get_call_analytics_category" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_call_analytics_category::invoke(context, input)); future.await }
        "ListCallAnalyticsCategories" | "list_call_analytics_categories" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_call_analytics_categories::invoke(context, input)); future.await }
        "ListCallAnalyticsJobs" | "list_call_analytics_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_call_analytics_jobs::invoke(context, input)); future.await }
        "ListLanguageModels" | "list_language_models" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_language_models::invoke(context, input)); future.await }
        "ListMedicalScribeJobs" | "list_medical_scribe_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_medical_scribe_jobs::invoke(context, input)); future.await }
        "ListMedicalTranscriptionJobs" | "list_medical_transcription_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_medical_transcription_jobs::invoke(context, input)); future.await }
        "ListMedicalVocabularies" | "list_medical_vocabularies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_medical_vocabularies::invoke(context, input)); future.await }
        "ListTranscriptionJobs" | "list_transcription_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_transcription_jobs::invoke(context, input)); future.await }
        "ListVocabularies" | "list_vocabularies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_vocabularies::invoke(context, input)); future.await }
        "ListVocabularyFilters" | "list_vocabulary_filters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_vocabulary_filters::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "transcribe"))),
    }
}
