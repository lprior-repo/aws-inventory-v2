use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "translate/op_describe_text_translation_job.rs"]
mod op_describe_text_translation_job;
#[path = "translate/op_list_parallel_data.rs"]
mod op_list_parallel_data;
#[path = "translate/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "translate/op_list_terminologies.rs"]
mod op_list_terminologies;
#[path = "translate/op_list_text_translation_jobs.rs"]
mod op_list_text_translation_jobs;

fn client(context: &Context) -> Result<aws_sdk_translate::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_translate::Client>("aws_sdk_translate", context.max_body_bytes(), || {
        let config = aws_sdk_translate::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_translate::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeTextTranslationJob" | "describe_text_translation_job" => true,
        "ListParallelData" | "list_parallel_data" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListTerminologies" | "list_terminologies" => true,
        "ListTextTranslationJobs" | "list_text_translation_jobs" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeTextTranslationJob" | "describe_text_translation_job" => op_describe_text_translation_job::invoke(context, input).await,
        "ListParallelData" | "list_parallel_data" => op_list_parallel_data::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListTerminologies" | "list_terminologies" => op_list_terminologies::invoke(context, input).await,
        "ListTextTranslationJobs" | "list_text_translation_jobs" => op_list_text_translation_jobs::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "translate"))),
    }
}
