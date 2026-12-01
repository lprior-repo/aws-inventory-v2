use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "eventbridge/op_create_event_bus.rs"]
mod op_create_event_bus;
#[path = "eventbridge/op_put_rule.rs"]
mod op_put_rule;

fn client(context: &Context) -> Result<aws_sdk_eventbridge::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_eventbridge::Client>("aws_sdk_eventbridge", context.max_body_bytes(), || {
        let config = aws_sdk_eventbridge::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_eventbridge::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateEventBus" | "create_event_bus" => true,
        "PutRule" | "put_rule" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateEventBus" | "create_event_bus" => op_create_event_bus::invoke(context, input).await,
        "PutRule" | "put_rule" => op_put_rule::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "eventbridge"))),
    }
}
