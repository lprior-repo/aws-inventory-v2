use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "sqs/op_create_queue.rs"]
mod op_create_queue;

fn client(context: &Context) -> Result<aws_sdk_sqs::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_sqs::Client>("aws_sdk_sqs", context.max_body_bytes(), || {
        let config = aws_sdk_sqs::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_sqs::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateQueue" | "create_queue")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateQueue" | "create_queue" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_queue::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sqs"))),
    }
}
