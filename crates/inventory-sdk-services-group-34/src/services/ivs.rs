use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListAdConfigurations" | "list_ad_configurations" | "ListChannels" | "list_channels" | "ListFailoverSlateConfigurations" | "list_failover_slate_configurations" | "ListPlaybackKeyPairs" | "list_playback_key_pairs" | "ListPlaybackRestrictionPolicies" | "list_playback_restriction_policies" | "ListRecordingConfigurations" | "list_recording_configurations" | "ListStreamKeys" | "list_stream_keys")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAdConfigurations" | "list_ad_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ad_configurations::invoke(context, input)); future.await }
        "ListChannels" | "list_channels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_channels::invoke(context, input)); future.await }
        "ListFailoverSlateConfigurations" | "list_failover_slate_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_failover_slate_configurations::invoke(context, input)); future.await }
        "ListPlaybackKeyPairs" | "list_playback_key_pairs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_playback_key_pairs::invoke(context, input)); future.await }
        "ListPlaybackRestrictionPolicies" | "list_playback_restriction_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_playback_restriction_policies::invoke(context, input)); future.await }
        "ListRecordingConfigurations" | "list_recording_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_recording_configurations::invoke(context, input)); future.await }
        "ListStreamKeys" | "list_stream_keys" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_stream_keys::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ivs"))),
    }
}
