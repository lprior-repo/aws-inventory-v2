use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "payment_cryptography/op_create_alias.rs"]
mod op_create_alias;
#[path = "payment_cryptography/op_create_key.rs"]
mod op_create_key;

fn client(context: &Context) -> Result<aws_sdk_paymentcryptography::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_paymentcryptography::Client>("aws_sdk_paymentcryptography", context.max_body_bytes(), || {
        let config = aws_sdk_paymentcryptography::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_paymentcryptography::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateAlias" | "create_alias" => true,
        "CreateKey" | "create_key" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAlias" | "create_alias" => op_create_alias::invoke(context, input).await,
        "CreateKey" | "create_key" => op_create_key::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "payment-cryptography"))),
    }
}
