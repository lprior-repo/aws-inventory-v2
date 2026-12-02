use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "mediapackage_vod/op_list_assets.rs"]
mod op_list_assets;
#[path = "mediapackage_vod/op_list_packaging_configurations.rs"]
mod op_list_packaging_configurations;
#[path = "mediapackage_vod/op_list_packaging_groups.rs"]
mod op_list_packaging_groups;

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
    matches!(operation, "ListAssets" | "list_assets" | "ListPackagingConfigurations" | "list_packaging_configurations" | "ListPackagingGroups" | "list_packaging_groups")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAssets" | "list_assets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_assets::invoke(context, input)); future.await }
        "ListPackagingConfigurations" | "list_packaging_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_packaging_configurations::invoke(context, input)); future.await }
        "ListPackagingGroups" | "list_packaging_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_packaging_groups::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mediapackage-vod"))),
    }
}
