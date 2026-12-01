use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "codedeploy/op_get_application.rs"]
mod op_get_application;
#[path = "codedeploy/op_get_deployment_config.rs"]
mod op_get_deployment_config;
#[path = "codedeploy/op_list_applications.rs"]
mod op_list_applications;
#[path = "codedeploy/op_list_deployment_configs.rs"]
mod op_list_deployment_configs;
#[path = "codedeploy/op_list_deployment_groups.rs"]
mod op_list_deployment_groups;
#[path = "codedeploy/op_list_deployments.rs"]
mod op_list_deployments;
#[path = "codedeploy/op_list_on_premises_instances.rs"]
mod op_list_on_premises_instances;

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
        "GetApplication" | "get_application" => true,
        "GetDeploymentConfig" | "get_deployment_config" => true,
        "ListApplications" | "list_applications" => true,
        "ListDeploymentConfigs" | "list_deployment_configs" => true,
        "ListDeploymentGroups" | "list_deployment_groups" => true,
        "ListDeployments" | "list_deployments" => true,
        "ListOnPremisesInstances" | "list_on_premises_instances" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetApplication" | "get_application" => op_get_application::invoke(context, input).await,
        "GetDeploymentConfig" | "get_deployment_config" => op_get_deployment_config::invoke(context, input).await,
        "ListApplications" | "list_applications" => op_list_applications::invoke(context, input).await,
        "ListDeploymentConfigs" | "list_deployment_configs" => op_list_deployment_configs::invoke(context, input).await,
        "ListDeploymentGroups" | "list_deployment_groups" => op_list_deployment_groups::invoke(context, input).await,
        "ListDeployments" | "list_deployments" => op_list_deployments::invoke(context, input).await,
        "ListOnPremisesInstances" | "list_on_premises_instances" => op_list_on_premises_instances::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codedeploy"))),
    }
}
