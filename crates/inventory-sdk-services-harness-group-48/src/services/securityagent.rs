use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "securityagent/op_create_application.rs"]
mod op_create_application;

fn client(context: &Context) -> Result<aws_sdk_securityagent::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_securityagent::Client>("aws_sdk_securityagent", context.max_body_bytes(), || {
        let config = aws_sdk_securityagent::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_securityagent::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateApplication" | "create_application" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => op_create_application::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "securityagent"))),
    }
}
