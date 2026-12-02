use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateDomain" | "create_domain" | "CreateSubscription" | "create_subscription")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDomain" | "create_domain" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_domain::invoke(context, input)); future.await }
        "CreateSubscription" | "create_subscription" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_subscription::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "connecthealth"))),
    }
}
