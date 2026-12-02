use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "ivs/op_create_ad_configuration.rs"]
mod op_create_ad_configuration;
#[path = "ivs/op_create_channel.rs"]
mod op_create_channel;
#[path = "ivs/op_create_recording_configuration.rs"]
mod op_create_recording_configuration;
#[path = "ivs/op_get_stream_key.rs"]
mod op_get_stream_key;
#[path = "ivs/op_import_playback_key_pair.rs"]
mod op_import_playback_key_pair;

fn client(context: &Context) -> Result<aws_sdk_ivs::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ivs::Client>("aws_sdk_ivs", context.max_body_bytes(), || {
        let config = aws_sdk_ivs::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ivs::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateAdConfiguration" | "create_ad_configuration" | "CreateChannel" | "create_channel" | "CreateRecordingConfiguration" | "create_recording_configuration" | "GetStreamKey" | "get_stream_key" | "ImportPlaybackKeyPair" | "import_playback_key_pair")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAdConfiguration" | "create_ad_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_ad_configuration::invoke(context, input)); future.await }
        "CreateChannel" | "create_channel" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_channel::invoke(context, input)); future.await }
        "CreateRecordingConfiguration" | "create_recording_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_recording_configuration::invoke(context, input)); future.await }
        "GetStreamKey" | "get_stream_key" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_stream_key::invoke(context, input)); future.await }
        "ImportPlaybackKeyPair" | "import_playback_key_pair" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_import_playback_key_pair::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ivs"))),
    }
}
