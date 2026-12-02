use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "wickr/op_create_network.rs"]
mod op_create_network;

fn client(context: &Context) -> Result<aws_sdk_wickr::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_wickr::Client>("aws_sdk_wickr", context.max_body_bytes(), || {
        let config = aws_sdk_wickr::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_wickr::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateNetwork" | "create_network")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateNetwork" | "create_network" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_network::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "wickr"))),
    }
}
