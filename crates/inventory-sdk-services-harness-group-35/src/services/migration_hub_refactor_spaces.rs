use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "migration_hub_refactor_spaces/op_create_application.rs"]
mod op_create_application;
#[path = "migration_hub_refactor_spaces/op_create_environment.rs"]
mod op_create_environment;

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
        "CreateApplication" | "create_application" => true,
        "CreateEnvironment" | "create_environment" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => op_create_application::invoke(context, input).await,
        "CreateEnvironment" | "create_environment" => op_create_environment::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "migration-hub-refactor-spaces"))),
    }
}
