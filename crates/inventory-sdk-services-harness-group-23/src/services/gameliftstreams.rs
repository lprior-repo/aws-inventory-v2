use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "gameliftstreams/op_create_application.rs"]
mod op_create_application;
#[path = "gameliftstreams/op_create_stream_group.rs"]
mod op_create_stream_group;

fn client(context: &Context) -> Result<aws_sdk_gameliftstreams::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_gameliftstreams::Client>("aws_sdk_gameliftstreams", context.max_body_bytes(), || {
        let config = aws_sdk_gameliftstreams::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_gameliftstreams::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateApplication" | "create_application" => true,
        "CreateStreamGroup" | "create_stream_group" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => op_create_application::invoke(context, input).await,
        "CreateStreamGroup" | "create_stream_group" => op_create_stream_group::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "gameliftstreams"))),
    }
}
