use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "appconfig/op_get_application.rs"]
mod op_get_application;
#[path = "appconfig/op_get_deployment_strategy.rs"]
mod op_get_deployment_strategy;
#[path = "appconfig/op_get_extension_association.rs"]
mod op_get_extension_association;
#[path = "appconfig/op_list_applications.rs"]
mod op_list_applications;
#[path = "appconfig/op_list_configuration_profiles.rs"]
mod op_list_configuration_profiles;
#[path = "appconfig/op_list_deployment_strategies.rs"]
mod op_list_deployment_strategies;
#[path = "appconfig/op_list_environments.rs"]
mod op_list_environments;
#[path = "appconfig/op_list_experiment_definitions.rs"]
mod op_list_experiment_definitions;
#[path = "appconfig/op_list_extension_associations.rs"]
mod op_list_extension_associations;

fn client(context: &Context) -> Result<aws_sdk_appconfig::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_appconfig::Client>("aws_sdk_appconfig", context.max_body_bytes(), || {
        let config = aws_sdk_appconfig::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_appconfig::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetApplication" | "get_application" | "GetDeploymentStrategy" | "get_deployment_strategy" | "GetExtensionAssociation" | "get_extension_association" | "ListApplications" | "list_applications" | "ListConfigurationProfiles" | "list_configuration_profiles" | "ListDeploymentStrategies" | "list_deployment_strategies" | "ListEnvironments" | "list_environments" | "ListExperimentDefinitions" | "list_experiment_definitions" | "ListExtensionAssociations" | "list_extension_associations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetApplication" | "get_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_application::invoke(context, input)); future.await }
        "GetDeploymentStrategy" | "get_deployment_strategy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_deployment_strategy::invoke(context, input)); future.await }
        "GetExtensionAssociation" | "get_extension_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_extension_association::invoke(context, input)); future.await }
        "ListApplications" | "list_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_applications::invoke(context, input)); future.await }
        "ListConfigurationProfiles" | "list_configuration_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configuration_profiles::invoke(context, input)); future.await }
        "ListDeploymentStrategies" | "list_deployment_strategies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_deployment_strategies::invoke(context, input)); future.await }
        "ListEnvironments" | "list_environments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_environments::invoke(context, input)); future.await }
        "ListExperimentDefinitions" | "list_experiment_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_experiment_definitions::invoke(context, input)); future.await }
        "ListExtensionAssociations" | "list_extension_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_extension_associations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appconfig"))),
    }
}
