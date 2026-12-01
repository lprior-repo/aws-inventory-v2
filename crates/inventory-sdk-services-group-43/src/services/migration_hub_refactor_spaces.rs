use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "migration_hub_refactor_spaces/op_list_applications.rs"]
mod op_list_applications;
#[path = "migration_hub_refactor_spaces/op_list_environments.rs"]
mod op_list_environments;
#[path = "migration_hub_refactor_spaces/op_list_services.rs"]
mod op_list_services;

fn client(context: &Context) -> Result<aws_sdk_migrationhubrefactorspaces::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_migrationhubrefactorspaces::Client>("aws_sdk_migrationhubrefactorspaces", context.max_body_bytes(), || {
        let config = aws_sdk_migrationhubrefactorspaces::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_migrationhubrefactorspaces::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListApplications" | "list_applications" => true,
        "ListEnvironments" | "list_environments" => true,
        "ListServices" | "list_services" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApplications" | "list_applications" => op_list_applications::invoke(context, input).await,
        "ListEnvironments" | "list_environments" => op_list_environments::invoke(context, input).await,
        "ListServices" | "list_services" => op_list_services::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "migration-hub-refactor-spaces"))),
    }
}
