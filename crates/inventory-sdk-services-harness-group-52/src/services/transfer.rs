use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "transfer/op_create_server.rs"]
mod op_create_server;

fn client(context: &Context) -> Result<aws_sdk_transfer::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_transfer::Client>("aws_sdk_transfer", context.max_body_bytes(), || {
        let config = aws_sdk_transfer::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_transfer::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateServer" | "create_server" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateServer" | "create_server" => op_create_server::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "transfer"))),
    }
}
