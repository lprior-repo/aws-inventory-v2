use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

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
    matches!(operation, "CreateSignalingChannel" | "create_signaling_channel" | "CreateStream" | "create_stream")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateSignalingChannel" | "create_signaling_channel" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_signaling_channel::invoke(context, input)); future.await }
        "CreateStream" | "create_stream" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_stream::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kinesis-video"))),
    }
}
