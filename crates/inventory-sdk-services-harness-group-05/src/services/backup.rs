use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "backup/op_create_backup_vault.rs"]
mod op_create_backup_vault;
#[path = "backup/op_create_framework.rs"]
mod op_create_framework;
#[path = "backup/op_create_legal_hold.rs"]
mod op_create_legal_hold;
#[path = "backup/op_create_tiering_configuration.rs"]
mod op_create_tiering_configuration;
#[path = "backup/op_start_backup_job.rs"]
mod op_start_backup_job;

fn client(context: &Context) -> Result<aws_sdk_backup::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_backup::Client>("aws_sdk_backup", context.max_body_bytes(), || {
        let config = aws_sdk_backup::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_backup::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateBackupVault" | "create_backup_vault" | "CreateFramework" | "create_framework" | "CreateLegalHold" | "create_legal_hold" | "CreateTieringConfiguration" | "create_tiering_configuration" | "StartBackupJob" | "start_backup_job")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateBackupVault" | "create_backup_vault" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_backup_vault::invoke(context, input)); future.await }
        "CreateFramework" | "create_framework" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_framework::invoke(context, input)); future.await }
        "CreateLegalHold" | "create_legal_hold" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_legal_hold::invoke(context, input)); future.await }
        "CreateTieringConfiguration" | "create_tiering_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_tiering_configuration::invoke(context, input)); future.await }
        "StartBackupJob" | "start_backup_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_backup_job::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "backup"))),
    }
}
