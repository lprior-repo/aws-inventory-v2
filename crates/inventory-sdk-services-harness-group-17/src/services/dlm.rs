use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "dlm/op_create_lifecycle_policy.rs"]
mod op_create_lifecycle_policy;

fn client(context: &Context) -> Result<aws_sdk_dlm::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_dlm::Client>("aws_sdk_dlm", context.max_body_bytes(), || {
        let config = aws_sdk_dlm::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_dlm::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateLifecyclePolicy" | "create_lifecycle_policy" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateLifecyclePolicy" | "create_lifecycle_policy" => op_create_lifecycle_policy::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "dlm"))),
    }
}
