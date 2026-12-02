use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "kinesis_video/op_describe_mapped_resource_configuration.rs"]
mod op_describe_mapped_resource_configuration;
#[path = "kinesis_video/op_list_signaling_channels.rs"]
mod op_list_signaling_channels;
#[path = "kinesis_video/op_list_streams.rs"]
mod op_list_streams;

fn client(context: &Context) -> Result<aws_sdk_kinesisvideo::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_kinesisvideo::Client>("aws_sdk_kinesisvideo", context.max_body_bytes(), || {
        let config = aws_sdk_kinesisvideo::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_kinesisvideo::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeMappedResourceConfiguration" | "describe_mapped_resource_configuration" | "ListSignalingChannels" | "list_signaling_channels" | "ListStreams" | "list_streams")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeMappedResourceConfiguration" | "describe_mapped_resource_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_mapped_resource_configuration::invoke(context, input)); future.await }
        "ListSignalingChannels" | "list_signaling_channels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_signaling_channels::invoke(context, input)); future.await }
        "ListStreams" | "list_streams" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_streams::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kinesis-video"))),
    }
}
