use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "launch_wizard/op_list_deployments.rs"]
mod op_list_deployments;

fn client(context: &Context) -> Result<aws_sdk_launchwizard::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_launchwizard::Client>("aws_sdk_launchwizard", context.max_body_bytes(), || {
        let config = aws_sdk_launchwizard::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_launchwizard::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListDeployments" | "list_deployments" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDeployments" | "list_deployments" => op_list_deployments::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "launch-wizard"))),
    }
}
