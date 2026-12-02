use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "sns/op_create_topic.rs"]
mod op_create_topic;
#[path = "sns/op_subscribe.rs"]
mod op_subscribe;

fn client(context: &Context) -> Result<aws_sdk_sns::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_sns::Client>("aws_sdk_sns", context.max_body_bytes(), || {
        let config = aws_sdk_sns::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_sns::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateTopic" | "create_topic" | "Subscribe" | "subscribe")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateTopic" | "create_topic" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_topic::invoke(context, input)); future.await }
        "Subscribe" | "subscribe" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_subscribe::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sns"))),
    }
}
