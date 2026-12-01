use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateTopic" | "create_topic" => true,
        "Subscribe" | "subscribe" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateTopic" | "create_topic" => op_create_topic::invoke(context, input).await,
        "Subscribe" | "subscribe" => op_subscribe::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sns"))),
    }
}
