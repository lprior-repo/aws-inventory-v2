use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_describe_endpoint;
mod op_describe_event_bus;
mod op_describe_event_source;
mod op_describe_rule;
mod op_list_api_destinations;
mod op_list_archives;
mod op_list_connections;
mod op_list_endpoints;
mod op_list_event_buses;
mod op_list_event_sources;
mod op_list_replays;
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
        "DescribeEndpoint" | "describe_endpoint" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_endpoint::invoke(context, input)); future.await }
        "DescribeEventBus" | "describe_event_bus" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_event_bus::invoke(context, input)); future.await }
        "DescribeEventSource" | "describe_event_source" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_event_source::invoke(context, input)); future.await }
        "DescribeRule" | "describe_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_rule::invoke(context, input)); future.await }
        "ListApiDestinations" | "list_api_destinations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_api_destinations::invoke(context, input)); future.await }
        "ListArchives" | "list_archives" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_archives::invoke(context, input)); future.await }
        "ListConnections" | "list_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connections::invoke(context, input)); future.await }
        "ListEndpoints" | "list_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_endpoints::invoke(context, input)); future.await }
        "ListEventBuses" | "list_event_buses" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_buses::invoke(context, input)); future.await }
        "ListEventSources" | "list_event_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_sources::invoke(context, input)); future.await }
        "ListReplays" | "list_replays" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_replays::invoke(context, input)); future.await }
        "ListRules" | "list_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rules::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "eventbridge"))),
    }
}
