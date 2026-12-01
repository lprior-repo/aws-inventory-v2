use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetChannelGroup" | "get_channel_group" => true,
        "ListChannelGroups" | "list_channel_groups" => true,
        "ListChannels" | "list_channels" => true,
        "ListOriginEndpoints" | "list_origin_endpoints" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetChannelGroup" | "get_channel_group" => op_get_channel_group::invoke(context, input).await,
        "ListChannelGroups" | "list_channel_groups" => op_list_channel_groups::invoke(context, input).await,
        "ListChannels" | "list_channels" => op_list_channels::invoke(context, input).await,
        "ListOriginEndpoints" | "list_origin_endpoints" => op_list_origin_endpoints::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mediapackagev2"))),
    }
}
