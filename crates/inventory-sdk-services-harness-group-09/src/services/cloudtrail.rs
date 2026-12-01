use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateChannel" | "create_channel" => true,
        "CreateDashboard" | "create_dashboard" => true,
        "CreateEventDataStore" | "create_event_data_store" => true,
        "CreateTrail" | "create_trail" => true,
        "StartImport" | "start_import" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateChannel" | "create_channel" => op_create_channel::invoke(context, input).await,
        "CreateDashboard" | "create_dashboard" => op_create_dashboard::invoke(context, input).await,
        "CreateEventDataStore" | "create_event_data_store" => op_create_event_data_store::invoke(context, input).await,
        "CreateTrail" | "create_trail" => op_create_trail::invoke(context, input).await,
        "StartImport" | "start_import" => op_start_import::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudtrail"))),
    }
}
