use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "oam/op_create_sink.rs"]
mod op_create_sink;

fn client(context: &Context) -> Result<aws_sdk_oam::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_oam::Client>("aws_sdk_oam", context.max_body_bytes(), || {
        let config = aws_sdk_oam::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_oam::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateSink" | "create_sink" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateSink" | "create_sink" => op_create_sink::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "oam"))),
    }
}
