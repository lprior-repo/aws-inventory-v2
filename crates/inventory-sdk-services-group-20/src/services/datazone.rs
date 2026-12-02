use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListDataSources" | "list_data_sources" | "ListDomains" | "list_domains" | "ListEnvironmentProfiles" | "list_environment_profiles" | "ListEnvironments" | "list_environments" | "ListProjectProfiles" | "list_project_profiles" | "ListProjects" | "list_projects")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDataSources" | "list_data_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_sources::invoke(context, input)); future.await }
        "ListDomains" | "list_domains" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_domains::invoke(context, input)); future.await }
        "ListEnvironmentProfiles" | "list_environment_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_environment_profiles::invoke(context, input)); future.await }
        "ListEnvironments" | "list_environments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_environments::invoke(context, input)); future.await }
        "ListProjectProfiles" | "list_project_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_project_profiles::invoke(context, input)); future.await }
        "ListProjects" | "list_projects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_projects::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "datazone"))),
    }
}
