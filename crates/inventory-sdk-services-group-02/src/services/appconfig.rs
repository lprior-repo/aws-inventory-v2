use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetApplication" | "get_application" => true,
        "GetDeploymentStrategy" | "get_deployment_strategy" => true,
        "GetExtensionAssociation" | "get_extension_association" => true,
        "ListApplications" | "list_applications" => true,
        "ListConfigurationProfiles" | "list_configuration_profiles" => true,
        "ListDeploymentStrategies" | "list_deployment_strategies" => true,
        "ListEnvironments" | "list_environments" => true,
        "ListExperimentDefinitions" | "list_experiment_definitions" => true,
        "ListExtensionAssociations" | "list_extension_associations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetApplication" | "get_application" => op_get_application::invoke(context, input).await,
        "GetDeploymentStrategy" | "get_deployment_strategy" => op_get_deployment_strategy::invoke(context, input).await,
        "GetExtensionAssociation" | "get_extension_association" => op_get_extension_association::invoke(context, input).await,
        "ListApplications" | "list_applications" => op_list_applications::invoke(context, input).await,
        "ListConfigurationProfiles" | "list_configuration_profiles" => op_list_configuration_profiles::invoke(context, input).await,
        "ListDeploymentStrategies" | "list_deployment_strategies" => op_list_deployment_strategies::invoke(context, input).await,
        "ListEnvironments" | "list_environments" => op_list_environments::invoke(context, input).await,
        "ListExperimentDefinitions" | "list_experiment_definitions" => op_list_experiment_definitions::invoke(context, input).await,
        "ListExtensionAssociations" | "list_extension_associations" => op_list_extension_associations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appconfig"))),
    }
}
