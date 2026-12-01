use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "ivs/op_list_ad_configurations.rs"]
mod op_list_ad_configurations;
#[path = "ivs/op_list_channels.rs"]
mod op_list_channels;
#[path = "ivs/op_list_failover_slate_configurations.rs"]
mod op_list_failover_slate_configurations;
#[path = "ivs/op_list_playback_key_pairs.rs"]
mod op_list_playback_key_pairs;
#[path = "ivs/op_list_playback_restriction_policies.rs"]
mod op_list_playback_restriction_policies;
#[path = "ivs/op_list_recording_configurations.rs"]
mod op_list_recording_configurations;
#[path = "ivs/op_list_stream_keys.rs"]
mod op_list_stream_keys;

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
        "ListAdConfigurations" | "list_ad_configurations" => true,
        "ListChannels" | "list_channels" => true,
        "ListFailoverSlateConfigurations" | "list_failover_slate_configurations" => true,
        "ListPlaybackKeyPairs" | "list_playback_key_pairs" => true,
        "ListPlaybackRestrictionPolicies" | "list_playback_restriction_policies" => true,
        "ListRecordingConfigurations" | "list_recording_configurations" => true,
        "ListStreamKeys" | "list_stream_keys" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAdConfigurations" | "list_ad_configurations" => op_list_ad_configurations::invoke(context, input).await,
        "ListChannels" | "list_channels" => op_list_channels::invoke(context, input).await,
        "ListFailoverSlateConfigurations" | "list_failover_slate_configurations" => op_list_failover_slate_configurations::invoke(context, input).await,
        "ListPlaybackKeyPairs" | "list_playback_key_pairs" => op_list_playback_key_pairs::invoke(context, input).await,
        "ListPlaybackRestrictionPolicies" | "list_playback_restriction_policies" => op_list_playback_restriction_policies::invoke(context, input).await,
        "ListRecordingConfigurations" | "list_recording_configurations" => op_list_recording_configurations::invoke(context, input).await,
        "ListStreamKeys" | "list_stream_keys" => op_list_stream_keys::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ivs"))),
    }
}
