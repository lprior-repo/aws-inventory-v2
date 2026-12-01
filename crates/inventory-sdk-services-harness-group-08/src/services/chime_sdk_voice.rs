use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "chime_sdk_voice/op_create_voice_connector.rs"]
mod op_create_voice_connector;

fn client(context: &Context) -> Result<aws_sdk_chimesdkvoice::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_chimesdkvoice::Client>("aws_sdk_chimesdkvoice", context.max_body_bytes(), || {
        let config = aws_sdk_chimesdkvoice::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_chimesdkvoice::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateVoiceConnector" | "create_voice_connector" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateVoiceConnector" | "create_voice_connector" => op_create_voice_connector::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "chime-sdk-voice"))),
    }
}
