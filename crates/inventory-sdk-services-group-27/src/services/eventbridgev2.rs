use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "eventbridgev2/op_describe_event_bus.rs"]
mod op_describe_event_bus;
#[path = "eventbridgev2/op_describe_event_source.rs"]
mod op_describe_event_source;
#[path = "eventbridgev2/op_list_event_buses.rs"]
mod op_list_event_buses;
#[path = "eventbridgev2/op_list_event_sources.rs"]
mod op_list_event_sources;
#[path = "eventbridgev2/op_list_resource_policies.rs"]
mod op_list_resource_policies;
#[path = "eventbridgev2/op_list_subscribers.rs"]
mod op_list_subscribers;

fn client(context: &Context) -> Result<aws_sdk_eventbridgev2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_eventbridgev2::Client>("aws_sdk_eventbridgev2", context.max_body_bytes(), || {
        let config = aws_sdk_eventbridgev2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_eventbridgev2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeEventBus" | "describe_event_bus" => true,
        "DescribeEventSource" | "describe_event_source" => true,
        "ListEventBuses" | "list_event_buses" => true,
        "ListEventSources" | "list_event_sources" => true,
        "ListResourcePolicies" | "list_resource_policies" => true,
        "ListSubscribers" | "list_subscribers" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeEventBus" | "describe_event_bus" => op_describe_event_bus::invoke(context, input).await,
        "DescribeEventSource" | "describe_event_source" => op_describe_event_source::invoke(context, input).await,
        "ListEventBuses" | "list_event_buses" => op_list_event_buses::invoke(context, input).await,
        "ListEventSources" | "list_event_sources" => op_list_event_sources::invoke(context, input).await,
        "ListResourcePolicies" | "list_resource_policies" => op_list_resource_policies::invoke(context, input).await,
        "ListSubscribers" | "list_subscribers" => op_list_subscribers::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "eventbridgev2"))),
    }
}
