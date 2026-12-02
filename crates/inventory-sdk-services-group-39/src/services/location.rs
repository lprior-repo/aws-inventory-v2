use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "location/op_list_geofence_collections.rs"]
mod op_list_geofence_collections;
#[path = "location/op_list_maps.rs"]
mod op_list_maps;
#[path = "location/op_list_place_indexes.rs"]
mod op_list_place_indexes;
#[path = "location/op_list_route_calculators.rs"]
mod op_list_route_calculators;
#[path = "location/op_list_trackers.rs"]
mod op_list_trackers;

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
    matches!(operation, "ListGeofenceCollections" | "list_geofence_collections" | "ListMaps" | "list_maps" | "ListPlaceIndexes" | "list_place_indexes" | "ListRouteCalculators" | "list_route_calculators" | "ListTrackers" | "list_trackers")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListGeofenceCollections" | "list_geofence_collections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_geofence_collections::invoke(context, input)); future.await }
        "ListMaps" | "list_maps" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_maps::invoke(context, input)); future.await }
        "ListPlaceIndexes" | "list_place_indexes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_place_indexes::invoke(context, input)); future.await }
        "ListRouteCalculators" | "list_route_calculators" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_route_calculators::invoke(context, input)); future.await }
        "ListTrackers" | "list_trackers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_trackers::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "location"))),
    }
}
