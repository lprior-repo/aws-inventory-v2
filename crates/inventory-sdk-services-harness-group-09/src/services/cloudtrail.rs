use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cloudtrail/op_create_channel.rs"]
mod op_create_channel;
#[path = "cloudtrail/op_create_dashboard.rs"]
mod op_create_dashboard;
#[path = "cloudtrail/op_create_event_data_store.rs"]
mod op_create_event_data_store;
#[path = "cloudtrail/op_create_trail.rs"]
mod op_create_trail;
#[path = "cloudtrail/op_start_import.rs"]
mod op_start_import;

fn client(context: &Context) -> Result<aws_sdk_cloudtrail::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cloudtrail::Client>("aws_sdk_cloudtrail", context.max_body_bytes(), || {
        let config = aws_sdk_cloudtrail::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cloudtrail::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateChannel" | "create_channel" | "CreateDashboard" | "create_dashboard" | "CreateEventDataStore" | "create_event_data_store" | "CreateTrail" | "create_trail" | "StartImport" | "start_import")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateChannel" | "create_channel" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_channel::invoke(context, input)); future.await }
        "CreateDashboard" | "create_dashboard" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_dashboard::invoke(context, input)); future.await }
        "CreateEventDataStore" | "create_event_data_store" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_event_data_store::invoke(context, input)); future.await }
        "CreateTrail" | "create_trail" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_trail::invoke(context, input)); future.await }
        "StartImport" | "start_import" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_import::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudtrail"))),
    }
}
