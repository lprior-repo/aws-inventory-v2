use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "mediaconnect/op_create_bridge.rs"]
mod op_create_bridge;
#[path = "mediaconnect/op_create_flow.rs"]
mod op_create_flow;
#[path = "mediaconnect/op_create_gateway.rs"]
mod op_create_gateway;

fn client(context: &Context) -> Result<aws_sdk_mediaconnect::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mediaconnect::Client>("aws_sdk_mediaconnect", context.max_body_bytes(), || {
        let config = aws_sdk_mediaconnect::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mediaconnect::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateBridge" | "create_bridge" => true,
        "CreateFlow" | "create_flow" => true,
        "CreateGateway" | "create_gateway" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateBridge" | "create_bridge" => op_create_bridge::invoke(context, input).await,
        "CreateFlow" | "create_flow" => op_create_flow::invoke(context, input).await,
        "CreateGateway" | "create_gateway" => op_create_gateway::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mediaconnect"))),
    }
}
