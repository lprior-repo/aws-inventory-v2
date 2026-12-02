use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "dynamodb_streams/op_list_streams.rs"]
mod op_list_streams;

fn client(context: &Context) -> Result<aws_sdk_dynamodbstreams::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_dynamodbstreams::Client>("aws_sdk_dynamodbstreams", context.max_body_bytes(), || {
        let config = aws_sdk_dynamodbstreams::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_dynamodbstreams::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListStreams" | "list_streams")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListStreams" | "list_streams" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_streams::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "dynamodb-streams"))),
    }
}
