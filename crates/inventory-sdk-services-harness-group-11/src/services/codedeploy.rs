use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "codedeploy/op_create_application.rs"]
mod op_create_application;
#[path = "codedeploy/op_create_deployment_config.rs"]
mod op_create_deployment_config;
#[path = "codedeploy/op_create_deployment_group.rs"]
mod op_create_deployment_group;

fn client(context: &Context) -> Result<aws_sdk_codedeploy::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_codedeploy::Client>("aws_sdk_codedeploy", context.max_body_bytes(), || {
        let config = aws_sdk_codedeploy::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_codedeploy::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateApplication" | "create_application" => true,
        "CreateDeploymentConfig" | "create_deployment_config" => true,
        "CreateDeploymentGroup" | "create_deployment_group" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => op_create_application::invoke(context, input).await,
        "CreateDeploymentConfig" | "create_deployment_config" => op_create_deployment_config::invoke(context, input).await,
        "CreateDeploymentGroup" | "create_deployment_group" => op_create_deployment_group::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codedeploy"))),
    }
}
