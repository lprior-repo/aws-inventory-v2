use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "mediapackage_vod/op_create_asset.rs"]
mod op_create_asset;
#[path = "mediapackage_vod/op_create_packaging_configuration.rs"]
mod op_create_packaging_configuration;
#[path = "mediapackage_vod/op_create_packaging_group.rs"]
mod op_create_packaging_group;

fn client(context: &Context) -> Result<aws_sdk_mediapackagevod::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mediapackagevod::Client>("aws_sdk_mediapackagevod", context.max_body_bytes(), || {
        let config = aws_sdk_mediapackagevod::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mediapackagevod::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateAsset" | "create_asset" => true,
        "CreatePackagingConfiguration" | "create_packaging_configuration" => true,
        "CreatePackagingGroup" | "create_packaging_group" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAsset" | "create_asset" => op_create_asset::invoke(context, input).await,
        "CreatePackagingConfiguration" | "create_packaging_configuration" => op_create_packaging_configuration::invoke(context, input).await,
        "CreatePackagingGroup" | "create_packaging_group" => op_create_packaging_group::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mediapackage-vod"))),
    }
}
