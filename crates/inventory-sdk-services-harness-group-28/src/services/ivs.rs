use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateAdConfiguration" | "create_ad_configuration" => true,
        "CreateChannel" | "create_channel" => true,
        "CreateRecordingConfiguration" | "create_recording_configuration" => true,
        "GetStreamKey" | "get_stream_key" => true,
        "ImportPlaybackKeyPair" | "import_playback_key_pair" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAdConfiguration" | "create_ad_configuration" => op_create_ad_configuration::invoke(context, input).await,
        "CreateChannel" | "create_channel" => op_create_channel::invoke(context, input).await,
        "CreateRecordingConfiguration" | "create_recording_configuration" => op_create_recording_configuration::invoke(context, input).await,
        "GetStreamKey" | "get_stream_key" => op_get_stream_key::invoke(context, input).await,
        "ImportPlaybackKeyPair" | "import_playback_key_pair" => op_import_playback_key_pair::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ivs"))),
    }
}
