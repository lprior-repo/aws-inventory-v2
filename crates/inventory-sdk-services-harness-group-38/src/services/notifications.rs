use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "notifications/op_create_event_rule.rs"]
mod op_create_event_rule;
#[path = "notifications/op_create_notification_configuration.rs"]
mod op_create_notification_configuration;

fn client(context: &Context) -> Result<aws_sdk_notifications::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_notifications::Client>("aws_sdk_notifications", context.max_body_bytes(), || {
        let config = aws_sdk_notifications::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_notifications::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateEventRule" | "create_event_rule" | "CreateNotificationConfiguration" | "create_notification_configuration")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateEventRule" | "create_event_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_event_rule::invoke(context, input)); future.await }
        "CreateNotificationConfiguration" | "create_notification_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_notification_configuration::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "notifications"))),
    }
}
