use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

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
    matches!(operation, "CreateApplication" | "create_application" | "CreateDeploymentConfig" | "create_deployment_config" | "CreateDeploymentGroup" | "create_deployment_group")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_application::invoke(context, input)); future.await }
        "CreateDeploymentConfig" | "create_deployment_config" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_deployment_config::invoke(context, input)); future.await }
        "CreateDeploymentGroup" | "create_deployment_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_deployment_group::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codedeploy"))),
    }
}
