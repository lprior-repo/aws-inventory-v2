use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeTextTranslationJob" | "describe_text_translation_job" | "ListParallelData" | "list_parallel_data" | "ListTagsForResource" | "list_tags_for_resource" | "ListTerminologies" | "list_terminologies" | "ListTextTranslationJobs" | "list_text_translation_jobs")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeTextTranslationJob" | "describe_text_translation_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_text_translation_job::invoke(context, input)); future.await }
        "ListParallelData" | "list_parallel_data" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_parallel_data::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListTerminologies" | "list_terminologies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_terminologies::invoke(context, input)); future.await }
        "ListTextTranslationJobs" | "list_text_translation_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_text_translation_jobs::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "translate"))),
    }
}
