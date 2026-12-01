use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "eventbridge/op_describe_endpoint.rs"]
mod op_describe_endpoint;
#[path = "eventbridge/op_describe_event_bus.rs"]
mod op_describe_event_bus;
#[path = "eventbridge/op_describe_event_source.rs"]
mod op_describe_event_source;
#[path = "eventbridge/op_describe_rule.rs"]
mod op_describe_rule;
#[path = "eventbridge/op_list_api_destinations.rs"]
mod op_list_api_destinations;
#[path = "eventbridge/op_list_archives.rs"]
mod op_list_archives;
#[path = "eventbridge/op_list_connections.rs"]
mod op_list_connections;
#[path = "eventbridge/op_list_endpoints.rs"]
mod op_list_endpoints;
#[path = "eventbridge/op_list_event_buses.rs"]
mod op_list_event_buses;
#[path = "eventbridge/op_list_event_sources.rs"]
mod op_list_event_sources;
#[path = "eventbridge/op_list_replays.rs"]
mod op_list_replays;
#[path = "eventbridge/op_list_rules.rs"]
mod op_list_rules;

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
    matches!(operation, "DescribeEndpoint" | "describe_endpoint" | "DescribeEventBus" | "describe_event_bus" | "DescribeEventSource" | "describe_event_source" | "DescribeRule" | "describe_rule" | "ListApiDestinations" | "list_api_destinations" | "ListArchives" | "list_archives" | "ListConnections" | "list_connections" | "ListEndpoints" | "list_endpoints" | "ListEventBuses" | "list_event_buses" | "ListEventSources" | "list_event_sources" | "ListReplays" | "list_replays" | "ListRules" | "list_rules")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeEndpoint" | "describe_endpoint" => op_describe_endpoint::invoke(context, input).await,
        "DescribeEventBus" | "describe_event_bus" => op_describe_event_bus::invoke(context, input).await,
        "DescribeEventSource" | "describe_event_source" => op_describe_event_source::invoke(context, input).await,
        "DescribeRule" | "describe_rule" => op_describe_rule::invoke(context, input).await,
        "ListApiDestinations" | "list_api_destinations" => op_list_api_destinations::invoke(context, input).await,
        "ListArchives" | "list_archives" => op_list_archives::invoke(context, input).await,
        "ListConnections" | "list_connections" => op_list_connections::invoke(context, input).await,
        "ListEndpoints" | "list_endpoints" => op_list_endpoints::invoke(context, input).await,
        "ListEventBuses" | "list_event_buses" => op_list_event_buses::invoke(context, input).await,
        "ListEventSources" | "list_event_sources" => op_list_event_sources::invoke(context, input).await,
        "ListReplays" | "list_replays" => op_list_replays::invoke(context, input).await,
        "ListRules" | "list_rules" => op_list_rules::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "eventbridge"))),
    }
}
