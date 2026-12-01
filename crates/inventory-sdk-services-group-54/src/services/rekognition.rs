use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "rekognition/op_describe_project_versions.rs"]
mod op_describe_project_versions;
#[path = "rekognition/op_describe_projects.rs"]
mod op_describe_projects;
#[path = "rekognition/op_list_collections.rs"]
mod op_list_collections;
#[path = "rekognition/op_list_media_analysis_jobs.rs"]
mod op_list_media_analysis_jobs;
#[path = "rekognition/op_list_stream_processors.rs"]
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
    match operation {
        "DescribeProjectVersions" | "describe_project_versions" => true,
        "DescribeProjects" | "describe_projects" => true,
        "ListCollections" | "list_collections" => true,
        "ListMediaAnalysisJobs" | "list_media_analysis_jobs" => true,
        "ListStreamProcessors" | "list_stream_processors" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeProjectVersions" | "describe_project_versions" => op_describe_project_versions::invoke(context, input).await,
        "DescribeProjects" | "describe_projects" => op_describe_projects::invoke(context, input).await,
        "ListCollections" | "list_collections" => op_list_collections::invoke(context, input).await,
        "ListMediaAnalysisJobs" | "list_media_analysis_jobs" => op_list_media_analysis_jobs::invoke(context, input).await,
        "ListStreamProcessors" | "list_stream_processors" => op_list_stream_processors::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "rekognition"))),
    }
}
