use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "interconnect/op_list_connections.rs"]
mod op_list_connections;

fn client(context: &Context) -> Result<aws_sdk_interconnect::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_interconnect::Client>("aws_sdk_interconnect", context.max_body_bytes(), || {
        let config = aws_sdk_interconnect::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_interconnect::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListConnections" | "list_connections")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListConnections" | "list_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connections::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "interconnect"))),
    }
}
