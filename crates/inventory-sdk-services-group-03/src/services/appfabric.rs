use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "appfabric/op_get_app_bundle.rs"]
mod op_get_app_bundle;
#[path = "appfabric/op_list_app_authorizations.rs"]
mod op_list_app_authorizations;
#[path = "appfabric/op_list_app_bundles.rs"]
mod op_list_app_bundles;
#[path = "appfabric/op_list_ingestion_destinations.rs"]
mod op_list_ingestion_destinations;
#[path = "appfabric/op_list_ingestions.rs"]
mod op_list_ingestions;

fn client(context: &Context) -> Result<aws_sdk_appfabric::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_appfabric::Client>("aws_sdk_appfabric", context.max_body_bytes(), || {
        let config = aws_sdk_appfabric::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_appfabric::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetAppBundle" | "get_app_bundle" => true,
        "ListAppAuthorizations" | "list_app_authorizations" => true,
        "ListAppBundles" | "list_app_bundles" => true,
        "ListIngestionDestinations" | "list_ingestion_destinations" => true,
        "ListIngestions" | "list_ingestions" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAppBundle" | "get_app_bundle" => op_get_app_bundle::invoke(context, input).await,
        "ListAppAuthorizations" | "list_app_authorizations" => op_list_app_authorizations::invoke(context, input).await,
        "ListAppBundles" | "list_app_bundles" => op_list_app_bundles::invoke(context, input).await,
        "ListIngestionDestinations" | "list_ingestion_destinations" => op_list_ingestion_destinations::invoke(context, input).await,
        "ListIngestions" | "list_ingestions" => op_list_ingestions::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appfabric"))),
    }
}
