use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "iotsecuretunneling/op_open_tunnel.rs"]
mod op_open_tunnel;

fn client(context: &Context) -> Result<aws_sdk_iotsecuretunneling::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_iotsecuretunneling::Client>("aws_sdk_iotsecuretunneling", context.max_body_bytes(), || {
        let config = aws_sdk_iotsecuretunneling::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_iotsecuretunneling::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "OpenTunnel" | "open_tunnel" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "OpenTunnel" | "open_tunnel" => op_open_tunnel::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iotsecuretunneling"))),
    }
}
