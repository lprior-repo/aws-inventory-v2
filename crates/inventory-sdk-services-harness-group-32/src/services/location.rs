use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "location/op_create_geofence_collection.rs"]
mod op_create_geofence_collection;
#[path = "location/op_create_tracker.rs"]
mod op_create_tracker;

fn client(context: &Context) -> Result<aws_sdk_location::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_location::Client>("aws_sdk_location", context.max_body_bytes(), || {
        let config = aws_sdk_location::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_location::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateGeofenceCollection" | "create_geofence_collection" | "CreateTracker" | "create_tracker")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateGeofenceCollection" | "create_geofence_collection" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_geofence_collection::invoke(context, input)); future.await }
        "CreateTracker" | "create_tracker" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_tracker::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "location"))),
    }
}
