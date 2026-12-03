use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_list_media_capture_pipelines;
mod op_list_media_insights_pipeline_configurations;
mod op_list_media_pipeline_kinesis_video_stream_pools;
mod op_list_media_pipelines;

fn client(context: &Context) -> Result<aws_sdk_chimesdkmediapipelines::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_chimesdkmediapipelines::Client>("aws_sdk_chimesdkmediapipelines", context.max_body_bytes(), || {
        let config = aws_sdk_chimesdkmediapipelines::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_chimesdkmediapipelines::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListMediaCapturePipelines" | "list_media_capture_pipelines" | "ListMediaInsightsPipelineConfigurations" | "list_media_insights_pipeline_configurations" | "ListMediaPipelineKinesisVideoStreamPools" | "list_media_pipeline_kinesis_video_stream_pools" | "ListMediaPipelines" | "list_media_pipelines")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListMediaCapturePipelines" | "list_media_capture_pipelines" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_media_capture_pipelines::invoke(context, input)); future.await }
        "ListMediaInsightsPipelineConfigurations" | "list_media_insights_pipeline_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_media_insights_pipeline_configurations::invoke(context, input)); future.await }
        "ListMediaPipelineKinesisVideoStreamPools" | "list_media_pipeline_kinesis_video_stream_pools" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_media_pipeline_kinesis_video_stream_pools::invoke(context, input)); future.await }
        "ListMediaPipelines" | "list_media_pipelines" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_media_pipelines::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "chime-sdk-media-pipelines"))),
    }
}
