use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "mediapackagev2/op_get_channel_group.rs"]
mod op_get_channel_group;
#[path = "mediapackagev2/op_list_channel_groups.rs"]
mod op_list_channel_groups;
#[path = "mediapackagev2/op_list_channels.rs"]
mod op_list_channels;
#[path = "mediapackagev2/op_list_origin_endpoints.rs"]
mod op_list_origin_endpoints;

fn client(context: &Context) -> Result<aws_sdk_mediapackagev2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mediapackagev2::Client>("aws_sdk_mediapackagev2", context.max_body_bytes(), || {
        let config = aws_sdk_mediapackagev2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mediapackagev2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetChannelGroup" | "get_channel_group" | "ListChannelGroups" | "list_channel_groups" | "ListChannels" | "list_channels" | "ListOriginEndpoints" | "list_origin_endpoints")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetChannelGroup" | "get_channel_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_channel_group::invoke(context, input)); future.await }
        "ListChannelGroups" | "list_channel_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_channel_groups::invoke(context, input)); future.await }
        "ListChannels" | "list_channels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_channels::invoke(context, input)); future.await }
        "ListOriginEndpoints" | "list_origin_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_origin_endpoints::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mediapackagev2"))),
    }
}
