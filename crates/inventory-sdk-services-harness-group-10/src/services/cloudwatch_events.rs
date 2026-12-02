use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cloudwatch_events/op_create_api_destination.rs"]
mod op_create_api_destination;
#[path = "cloudwatch_events/op_create_archive.rs"]
mod op_create_archive;
#[path = "cloudwatch_events/op_create_connection.rs"]
mod op_create_connection;
#[path = "cloudwatch_events/op_create_event_bus.rs"]
mod op_create_event_bus;
#[path = "cloudwatch_events/op_put_rule.rs"]
mod op_put_rule;
#[path = "cloudwatch_events/op_start_replay.rs"]
mod op_start_replay;

fn client(context: &Context) -> Result<aws_sdk_cloudwatchevents::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cloudwatchevents::Client>("aws_sdk_cloudwatchevents", context.max_body_bytes(), || {
        let config = aws_sdk_cloudwatchevents::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cloudwatchevents::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateApiDestination" | "create_api_destination" | "CreateArchive" | "create_archive" | "CreateConnection" | "create_connection" | "CreateEventBus" | "create_event_bus" | "PutRule" | "put_rule" | "StartReplay" | "start_replay")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApiDestination" | "create_api_destination" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_api_destination::invoke(context, input)); future.await }
        "CreateArchive" | "create_archive" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_archive::invoke(context, input)); future.await }
        "CreateConnection" | "create_connection" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_connection::invoke(context, input)); future.await }
        "CreateEventBus" | "create_event_bus" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_event_bus::invoke(context, input)); future.await }
        "PutRule" | "put_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_rule::invoke(context, input)); future.await }
        "StartReplay" | "start_replay" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_replay::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudwatch-events"))),
    }
}
