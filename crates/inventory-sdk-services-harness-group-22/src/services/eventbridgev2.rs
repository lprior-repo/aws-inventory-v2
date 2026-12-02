use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "eventbridgev2/op_create_event_bus.rs"]
mod op_create_event_bus;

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
    matches!(operation, "CreateEventBus" | "create_event_bus")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateEventBus" | "create_event_bus" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_event_bus::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "eventbridgev2"))),
    }
}
