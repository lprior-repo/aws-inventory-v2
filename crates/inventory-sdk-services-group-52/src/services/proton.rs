use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "proton/op_list_components.rs"]
mod op_list_components;
#[path = "proton/op_list_environment_account_connections.rs"]
mod op_list_environment_account_connections;
#[path = "proton/op_list_environment_template_versions.rs"]
mod op_list_environment_template_versions;
#[path = "proton/op_list_environment_templates.rs"]
mod op_list_environment_templates;
#[path = "proton/op_list_environments.rs"]
mod op_list_environments;
#[path = "proton/op_list_repositories.rs"]
mod op_list_repositories;
#[path = "proton/op_list_service_instances.rs"]
mod op_list_service_instances;
#[path = "proton/op_list_service_template_versions.rs"]
mod op_list_service_template_versions;
#[path = "proton/op_list_service_templates.rs"]
mod op_list_service_templates;
#[path = "proton/op_list_services.rs"]
mod op_list_services;

fn client(context: &Context) -> Result<aws_sdk_proton::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_proton::Client>("aws_sdk_proton", context.max_body_bytes(), || {
        let config = aws_sdk_proton::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_proton::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListComponents" | "list_components" => true,
        "ListEnvironmentAccountConnections" | "list_environment_account_connections" => true,
        "ListEnvironmentTemplateVersions" | "list_environment_template_versions" => true,
        "ListEnvironmentTemplates" | "list_environment_templates" => true,
        "ListEnvironments" | "list_environments" => true,
        "ListRepositories" | "list_repositories" => true,
        "ListServiceInstances" | "list_service_instances" => true,
        "ListServiceTemplateVersions" | "list_service_template_versions" => true,
        "ListServiceTemplates" | "list_service_templates" => true,
        "ListServices" | "list_services" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListComponents" | "list_components" => op_list_components::invoke(context, input).await,
        "ListEnvironmentAccountConnections" | "list_environment_account_connections" => op_list_environment_account_connections::invoke(context, input).await,
        "ListEnvironmentTemplateVersions" | "list_environment_template_versions" => op_list_environment_template_versions::invoke(context, input).await,
        "ListEnvironmentTemplates" | "list_environment_templates" => op_list_environment_templates::invoke(context, input).await,
        "ListEnvironments" | "list_environments" => op_list_environments::invoke(context, input).await,
        "ListRepositories" | "list_repositories" => op_list_repositories::invoke(context, input).await,
        "ListServiceInstances" | "list_service_instances" => op_list_service_instances::invoke(context, input).await,
        "ListServiceTemplateVersions" | "list_service_template_versions" => op_list_service_template_versions::invoke(context, input).await,
        "ListServiceTemplates" | "list_service_templates" => op_list_service_templates::invoke(context, input).await,
        "ListServices" | "list_services" => op_list_services::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "proton"))),
    }
}
