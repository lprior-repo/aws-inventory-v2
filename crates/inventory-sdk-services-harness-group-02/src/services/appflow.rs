use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "appflow/op_create_flow.rs"]
mod op_create_flow;

fn client(context: &Context) -> Result<aws_sdk_appflow::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_appflow::Client>("aws_sdk_appflow", context.max_body_bytes(), || {
        let config = aws_sdk_appflow::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_appflow::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateFlow" | "create_flow" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateFlow" | "create_flow" => op_create_flow::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appflow"))),
    }
}
