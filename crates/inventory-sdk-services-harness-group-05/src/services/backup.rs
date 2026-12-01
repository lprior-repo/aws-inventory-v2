use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateBackupVault" | "create_backup_vault" => true,
        "CreateFramework" | "create_framework" => true,
        "CreateLegalHold" | "create_legal_hold" => true,
        "CreateTieringConfiguration" | "create_tiering_configuration" => true,
        "StartBackupJob" | "start_backup_job" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateBackupVault" | "create_backup_vault" => op_create_backup_vault::invoke(context, input).await,
        "CreateFramework" | "create_framework" => op_create_framework::invoke(context, input).await,
        "CreateLegalHold" | "create_legal_hold" => op_create_legal_hold::invoke(context, input).await,
        "CreateTieringConfiguration" | "create_tiering_configuration" => op_create_tiering_configuration::invoke(context, input).await,
        "StartBackupJob" | "start_backup_job" => op_start_backup_job::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "backup"))),
    }
}
