use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "cloudwatchomni/op_create_domain.rs"]
mod op_create_domain;
#[path = "cloudwatchomni/op_create_space.rs"]
mod op_create_space;
#[path = "cloudwatchomni/op_create_view.rs"]
mod op_create_view;

fn client(context: &Context) -> Result<aws_sdk_cloudwatchomni::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cloudwatchomni::Client>("aws_sdk_cloudwatchomni", context.max_body_bytes(), || {
        let config = aws_sdk_cloudwatchomni::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cloudwatchomni::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateDomain" | "create_domain" => true,
        "CreateSpace" | "create_space" => true,
        "CreateView" | "create_view" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDomain" | "create_domain" => op_create_domain::invoke(context, input).await,
        "CreateSpace" | "create_space" => op_create_space::invoke(context, input).await,
        "CreateView" | "create_view" => op_create_view::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudwatchomni"))),
    }
}
