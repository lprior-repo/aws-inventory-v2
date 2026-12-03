use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_describe_project_versions;
mod op_describe_projects;
mod op_list_collections;
mod op_list_media_analysis_jobs;
mod op_list_stream_processors;

fn client(context: &Context) -> Result<aws_sdk_rekognition::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_rekognition::Client>("aws_sdk_rekognition", context.max_body_bytes(), || {
        let config = aws_sdk_rekognition::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_rekognition::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeProjectVersions" | "describe_project_versions" | "DescribeProjects" | "describe_projects" | "ListCollections" | "list_collections" | "ListMediaAnalysisJobs" | "list_media_analysis_jobs" | "ListStreamProcessors" | "list_stream_processors")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeProjectVersions" | "describe_project_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_project_versions::invoke(context, input)); future.await }
        "DescribeProjects" | "describe_projects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_projects::invoke(context, input)); future.await }
        "ListCollections" | "list_collections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_collections::invoke(context, input)); future.await }
        "ListMediaAnalysisJobs" | "list_media_analysis_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_media_analysis_jobs::invoke(context, input)); future.await }
        "ListStreamProcessors" | "list_stream_processors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_stream_processors::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "rekognition"))),
    }
}
