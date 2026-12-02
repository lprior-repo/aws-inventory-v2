use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateBridge" | "create_bridge" | "CreateFlow" | "create_flow" | "CreateGateway" | "create_gateway")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateBridge" | "create_bridge" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_bridge::invoke(context, input)); future.await }
        "CreateFlow" | "create_flow" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_flow::invoke(context, input)); future.await }
        "CreateGateway" | "create_gateway" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_gateway::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mediaconnect"))),
    }
}
