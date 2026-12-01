use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "ssm/op_create_activation.rs"]
mod op_create_activation;

fn client(context: &Context) -> Result<aws_sdk_ssm::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ssm::Client>("aws_sdk_ssm", context.max_body_bytes(), || {
        let config = aws_sdk_ssm::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ssm::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateActivation" | "create_activation" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateActivation" | "create_activation" => op_create_activation::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ssm"))),
    }
}
