use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "connecthealth/op_create_domain.rs"]
mod op_create_domain;
#[path = "connecthealth/op_create_subscription.rs"]
mod op_create_subscription;

fn client(context: &Context) -> Result<aws_sdk_connecthealth::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_connecthealth::Client>("aws_sdk_connecthealth", context.max_body_bytes(), || {
        let config = aws_sdk_connecthealth::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_connecthealth::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateDomain" | "create_domain" => true,
        "CreateSubscription" | "create_subscription" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDomain" | "create_domain" => op_create_domain::invoke(context, input).await,
        "CreateSubscription" | "create_subscription" => op_create_subscription::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "connecthealth"))),
    }
}
