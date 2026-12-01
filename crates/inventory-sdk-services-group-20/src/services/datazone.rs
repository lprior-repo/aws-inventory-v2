use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "datazone/op_list_data_sources.rs"]
mod op_list_data_sources;
#[path = "datazone/op_list_domains.rs"]
mod op_list_domains;
#[path = "datazone/op_list_environment_profiles.rs"]
mod op_list_environment_profiles;
#[path = "datazone/op_list_environments.rs"]
mod op_list_environments;
#[path = "datazone/op_list_project_profiles.rs"]
mod op_list_project_profiles;
#[path = "datazone/op_list_projects.rs"]
mod op_list_projects;

fn client(context: &Context) -> Result<aws_sdk_datazone::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_datazone::Client>("aws_sdk_datazone", context.max_body_bytes(), || {
        let config = aws_sdk_datazone::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_datazone::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListDataSources" | "list_data_sources" => true,
        "ListDomains" | "list_domains" => true,
        "ListEnvironmentProfiles" | "list_environment_profiles" => true,
        "ListEnvironments" | "list_environments" => true,
        "ListProjectProfiles" | "list_project_profiles" => true,
        "ListProjects" | "list_projects" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDataSources" | "list_data_sources" => op_list_data_sources::invoke(context, input).await,
        "ListDomains" | "list_domains" => op_list_domains::invoke(context, input).await,
        "ListEnvironmentProfiles" | "list_environment_profiles" => op_list_environment_profiles::invoke(context, input).await,
        "ListEnvironments" | "list_environments" => op_list_environments::invoke(context, input).await,
        "ListProjectProfiles" | "list_project_profiles" => op_list_project_profiles::invoke(context, input).await,
        "ListProjects" | "list_projects" => op_list_projects::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "datazone"))),
    }
}
