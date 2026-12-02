use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListApplications" | "list_applications" | "ListEnvironments" | "list_environments" | "ListServices" | "list_services")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApplications" | "list_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_applications::invoke(context, input)); future.await }
        "ListEnvironments" | "list_environments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_environments::invoke(context, input)); future.await }
        "ListServices" | "list_services" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_services::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "migration-hub-refactor-spaces"))),
    }
}
