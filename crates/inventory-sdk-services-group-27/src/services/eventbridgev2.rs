use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_describe_event_bus;
mod op_describe_event_source;
mod op_list_event_buses;
mod op_list_event_sources;
mod op_list_resource_policies;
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
    matches!(operation, "DescribeEventBus" | "describe_event_bus" | "DescribeEventSource" | "describe_event_source" | "ListEventBuses" | "list_event_buses" | "ListEventSources" | "list_event_sources" | "ListResourcePolicies" | "list_resource_policies" | "ListSubscribers" | "list_subscribers")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeEventBus" | "describe_event_bus" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_event_bus::invoke(context, input)); future.await }
        "DescribeEventSource" | "describe_event_source" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_event_source::invoke(context, input)); future.await }
        "ListEventBuses" | "list_event_buses" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_buses::invoke(context, input)); future.await }
        "ListEventSources" | "list_event_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_sources::invoke(context, input)); future.await }
        "ListResourcePolicies" | "list_resource_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_policies::invoke(context, input)); future.await }
        "ListSubscribers" | "list_subscribers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_subscribers::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "eventbridgev2"))),
    }
}
