use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListComponents" | "list_components" | "ListEnvironmentAccountConnections" | "list_environment_account_connections" | "ListEnvironmentTemplateVersions" | "list_environment_template_versions" | "ListEnvironmentTemplates" | "list_environment_templates" | "ListEnvironments" | "list_environments" | "ListRepositories" | "list_repositories" | "ListServiceInstances" | "list_service_instances" | "ListServiceTemplateVersions" | "list_service_template_versions" | "ListServiceTemplates" | "list_service_templates" | "ListServices" | "list_services")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListComponents" | "list_components" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_components::invoke(context, input)); future.await }
        "ListEnvironmentAccountConnections" | "list_environment_account_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_environment_account_connections::invoke(context, input)); future.await }
        "ListEnvironmentTemplateVersions" | "list_environment_template_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_environment_template_versions::invoke(context, input)); future.await }
        "ListEnvironmentTemplates" | "list_environment_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_environment_templates::invoke(context, input)); future.await }
        "ListEnvironments" | "list_environments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_environments::invoke(context, input)); future.await }
        "ListRepositories" | "list_repositories" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_repositories::invoke(context, input)); future.await }
        "ListServiceInstances" | "list_service_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_service_instances::invoke(context, input)); future.await }
        "ListServiceTemplateVersions" | "list_service_template_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_service_template_versions::invoke(context, input)); future.await }
        "ListServiceTemplates" | "list_service_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_service_templates::invoke(context, input)); future.await }
        "ListServices" | "list_services" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_services::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "proton"))),
    }
}
