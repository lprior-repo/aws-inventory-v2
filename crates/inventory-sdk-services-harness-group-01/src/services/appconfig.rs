use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateApplication" | "create_application" | "CreateConfigurationProfile" | "create_configuration_profile" | "CreateEnvironment" | "create_environment" | "CreateExperimentDefinition" | "create_experiment_definition" | "CreateExtension" | "create_extension" | "CreateExtensionAssociation" | "create_extension_association")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_application::invoke(context, input)); future.await }
        "CreateConfigurationProfile" | "create_configuration_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_configuration_profile::invoke(context, input)); future.await }
        "CreateEnvironment" | "create_environment" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_environment::invoke(context, input)); future.await }
        "CreateExperimentDefinition" | "create_experiment_definition" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_experiment_definition::invoke(context, input)); future.await }
        "CreateExtension" | "create_extension" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_extension::invoke(context, input)); future.await }
        "CreateExtensionAssociation" | "create_extension_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_extension_association::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appconfig"))),
    }
}
