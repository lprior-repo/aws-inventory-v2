use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "pipes/op_list_pipes.rs"]
mod op_list_pipes;

fn client(context: &Context) -> Result<aws_sdk_pipes::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_pipes::Client>("aws_sdk_pipes", context.max_body_bytes(), || {
        let config = aws_sdk_pipes::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_pipes::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListPipes" | "list_pipes" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListPipes" | "list_pipes" => op_list_pipes::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "pipes"))),
    }
}
