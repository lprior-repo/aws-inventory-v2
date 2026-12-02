use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "mediapackagev2/op_create_channel.rs"]
mod op_create_channel;
#[path = "mediapackagev2/op_create_channel_group.rs"]
mod op_create_channel_group;
#[path = "mediapackagev2/op_create_origin_endpoint.rs"]
mod op_create_origin_endpoint;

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
    matches!(operation, "CreateChannel" | "create_channel" | "CreateChannelGroup" | "create_channel_group" | "CreateOriginEndpoint" | "create_origin_endpoint")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateChannel" | "create_channel" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_channel::invoke(context, input)); future.await }
        "CreateChannelGroup" | "create_channel_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_channel_group::invoke(context, input)); future.await }
        "CreateOriginEndpoint" | "create_origin_endpoint" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_origin_endpoint::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mediapackagev2"))),
    }
}
