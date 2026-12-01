use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "kinesis_video/op_create_signaling_channel.rs"]
mod op_create_signaling_channel;
#[path = "kinesis_video/op_create_stream.rs"]
mod op_create_stream;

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
    match operation {
        "CreateSignalingChannel" | "create_signaling_channel" => true,
        "CreateStream" | "create_stream" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateSignalingChannel" | "create_signaling_channel" => op_create_signaling_channel::invoke(context, input).await,
        "CreateStream" | "create_stream" => op_create_stream::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kinesis-video"))),
    }
}
