use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "chatbot/op_create_custom_action.rs"]
mod op_create_custom_action;

fn client(context: &Context) -> Result<aws_sdk_chatbot::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_chatbot::Client>("aws_sdk_chatbot", context.max_body_bytes(), || {
        let config = aws_sdk_chatbot::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_chatbot::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateCustomAction" | "create_custom_action" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCustomAction" | "create_custom_action" => op_create_custom_action::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "chatbot"))),
    }
}
