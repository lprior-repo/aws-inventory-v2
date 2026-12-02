use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateAsset" | "create_asset" | "CreatePackagingConfiguration" | "create_packaging_configuration" | "CreatePackagingGroup" | "create_packaging_group")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAsset" | "create_asset" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_asset::invoke(context, input)); future.await }
        "CreatePackagingConfiguration" | "create_packaging_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_packaging_configuration::invoke(context, input)); future.await }
        "CreatePackagingGroup" | "create_packaging_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_packaging_group::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mediapackage-vod"))),
    }
}
