use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "firehose/op_create_delivery_stream.rs"]
mod op_create_delivery_stream;

fn client(context: &Context) -> Result<aws_sdk_firehose::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_firehose::Client>("aws_sdk_firehose", context.max_body_bytes(), || {
        let config = aws_sdk_firehose::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_firehose::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateDeliveryStream" | "create_delivery_stream")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDeliveryStream" | "create_delivery_stream" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_delivery_stream::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "firehose"))),
    }
}
