use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "kinesis/op_describe_stream_summary.rs"]
mod op_describe_stream_summary;
#[path = "kinesis/op_list_channels.rs"]
mod op_list_channels;
#[path = "kinesis/op_list_stream_consumers.rs"]
mod op_list_stream_consumers;
#[path = "kinesis/op_list_streams.rs"]
mod op_list_streams;

fn client(context: &Context) -> Result<aws_sdk_kinesis::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_kinesis::Client>("aws_sdk_kinesis", context.max_body_bytes(), || {
        let config = aws_sdk_kinesis::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_kinesis::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeStreamSummary" | "describe_stream_summary" | "ListChannels" | "list_channels" | "ListStreamConsumers" | "list_stream_consumers" | "ListStreams" | "list_streams")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeStreamSummary" | "describe_stream_summary" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_stream_summary::invoke(context, input)); future.await }
        "ListChannels" | "list_channels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_channels::invoke(context, input)); future.await }
        "ListStreamConsumers" | "list_stream_consumers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_stream_consumers::invoke(context, input)); future.await }
        "ListStreams" | "list_streams" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_streams::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kinesis"))),
    }
}
