use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListGeofenceCollections" | "list_geofence_collections" => true,
        "ListMaps" | "list_maps" => true,
        "ListPlaceIndexes" | "list_place_indexes" => true,
        "ListRouteCalculators" | "list_route_calculators" => true,
        "ListTrackers" | "list_trackers" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListGeofenceCollections" | "list_geofence_collections" => op_list_geofence_collections::invoke(context, input).await,
        "ListMaps" | "list_maps" => op_list_maps::invoke(context, input).await,
        "ListPlaceIndexes" | "list_place_indexes" => op_list_place_indexes::invoke(context, input).await,
        "ListRouteCalculators" | "list_route_calculators" => op_list_route_calculators::invoke(context, input).await,
        "ListTrackers" | "list_trackers" => op_list_trackers::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "location"))),
    }
}
