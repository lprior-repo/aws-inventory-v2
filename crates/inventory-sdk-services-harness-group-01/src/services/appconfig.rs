use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "appconfig/op_create_application.rs"]
mod op_create_application;
#[path = "appconfig/op_create_configuration_profile.rs"]
mod op_create_configuration_profile;
#[path = "appconfig/op_create_environment.rs"]
mod op_create_environment;
#[path = "appconfig/op_create_experiment_definition.rs"]
mod op_create_experiment_definition;
#[path = "appconfig/op_create_extension.rs"]
mod op_create_extension;
#[path = "appconfig/op_create_extension_association.rs"]
mod op_create_extension_association;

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
        "CreateApplication" | "create_application" => true,
        "CreateConfigurationProfile" | "create_configuration_profile" => true,
        "CreateEnvironment" | "create_environment" => true,
        "CreateExperimentDefinition" | "create_experiment_definition" => true,
        "CreateExtension" | "create_extension" => true,
        "CreateExtensionAssociation" | "create_extension_association" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => op_create_application::invoke(context, input).await,
        "CreateConfigurationProfile" | "create_configuration_profile" => op_create_configuration_profile::invoke(context, input).await,
        "CreateEnvironment" | "create_environment" => op_create_environment::invoke(context, input).await,
        "CreateExperimentDefinition" | "create_experiment_definition" => op_create_experiment_definition::invoke(context, input).await,
        "CreateExtension" | "create_extension" => op_create_extension::invoke(context, input).await,
        "CreateExtensionAssociation" | "create_extension_association" => op_create_extension_association::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appconfig"))),
    }
}
