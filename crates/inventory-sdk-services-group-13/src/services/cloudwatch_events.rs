use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cloudwatch_events/op_describe_api_destination.rs"]
mod op_describe_api_destination;
#[path = "cloudwatch_events/op_describe_archive.rs"]
mod op_describe_archive;
#[path = "cloudwatch_events/op_describe_connection.rs"]
mod op_describe_connection;
#[path = "cloudwatch_events/op_describe_event_bus.rs"]
mod op_describe_event_bus;
#[path = "cloudwatch_events/op_list_api_destinations.rs"]
mod op_list_api_destinations;
#[path = "cloudwatch_events/op_list_archives.rs"]
mod op_list_archives;
#[path = "cloudwatch_events/op_list_connections.rs"]
mod op_list_connections;
#[path = "cloudwatch_events/op_list_event_buses.rs"]
mod op_list_event_buses;
#[path = "cloudwatch_events/op_list_event_sources.rs"]
mod op_list_event_sources;
#[path = "cloudwatch_events/op_list_replays.rs"]
mod op_list_replays;
#[path = "cloudwatch_events/op_list_rules.rs"]
mod op_list_rules;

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
    matches!(operation, "DescribeApiDestination" | "describe_api_destination" | "DescribeArchive" | "describe_archive" | "DescribeConnection" | "describe_connection" | "DescribeEventBus" | "describe_event_bus" | "ListApiDestinations" | "list_api_destinations" | "ListArchives" | "list_archives" | "ListConnections" | "list_connections" | "ListEventBuses" | "list_event_buses" | "ListEventSources" | "list_event_sources" | "ListReplays" | "list_replays" | "ListRules" | "list_rules")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeApiDestination" | "describe_api_destination" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_api_destination::invoke(context, input)); future.await }
        "DescribeArchive" | "describe_archive" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_archive::invoke(context, input)); future.await }
        "DescribeConnection" | "describe_connection" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_connection::invoke(context, input)); future.await }
        "DescribeEventBus" | "describe_event_bus" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_event_bus::invoke(context, input)); future.await }
        "ListApiDestinations" | "list_api_destinations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_api_destinations::invoke(context, input)); future.await }
        "ListArchives" | "list_archives" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_archives::invoke(context, input)); future.await }
        "ListConnections" | "list_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connections::invoke(context, input)); future.await }
        "ListEventBuses" | "list_event_buses" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_buses::invoke(context, input)); future.await }
        "ListEventSources" | "list_event_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_sources::invoke(context, input)); future.await }
        "ListReplays" | "list_replays" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_replays::invoke(context, input)); future.await }
        "ListRules" | "list_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rules::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudwatch-events"))),
    }
}
