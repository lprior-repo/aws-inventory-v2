use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeApiDestination" | "describe_api_destination" => true,
        "DescribeArchive" | "describe_archive" => true,
        "DescribeConnection" | "describe_connection" => true,
        "DescribeEventBus" | "describe_event_bus" => true,
        "ListApiDestinations" | "list_api_destinations" => true,
        "ListArchives" | "list_archives" => true,
        "ListConnections" | "list_connections" => true,
        "ListEventBuses" | "list_event_buses" => true,
        "ListEventSources" | "list_event_sources" => true,
        "ListReplays" | "list_replays" => true,
        "ListRules" | "list_rules" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeApiDestination" | "describe_api_destination" => op_describe_api_destination::invoke(context, input).await,
        "DescribeArchive" | "describe_archive" => op_describe_archive::invoke(context, input).await,
        "DescribeConnection" | "describe_connection" => op_describe_connection::invoke(context, input).await,
        "DescribeEventBus" | "describe_event_bus" => op_describe_event_bus::invoke(context, input).await,
        "ListApiDestinations" | "list_api_destinations" => op_list_api_destinations::invoke(context, input).await,
        "ListArchives" | "list_archives" => op_list_archives::invoke(context, input).await,
        "ListConnections" | "list_connections" => op_list_connections::invoke(context, input).await,
        "ListEventBuses" | "list_event_buses" => op_list_event_buses::invoke(context, input).await,
        "ListEventSources" | "list_event_sources" => op_list_event_sources::invoke(context, input).await,
        "ListReplays" | "list_replays" => op_list_replays::invoke(context, input).await,
        "ListRules" | "list_rules" => op_list_rules::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudwatch-events"))),
    }
}
