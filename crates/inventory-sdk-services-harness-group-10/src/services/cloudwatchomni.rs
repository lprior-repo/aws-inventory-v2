use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateDomain" | "create_domain" | "CreateSpace" | "create_space" | "CreateView" | "create_view")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDomain" | "create_domain" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_domain::invoke(context, input)); future.await }
        "CreateSpace" | "create_space" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_space::invoke(context, input)); future.await }
        "CreateView" | "create_view" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_view::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudwatchomni"))),
    }
}
