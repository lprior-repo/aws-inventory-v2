use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "iottwinmaker/op_create_entity.rs"]
mod op_create_entity;
#[path = "iottwinmaker/op_create_scene.rs"]
mod op_create_scene;
#[path = "iottwinmaker/op_create_sync_job.rs"]
mod op_create_sync_job;
#[path = "iottwinmaker/op_create_workspace.rs"]
mod op_create_workspace;
#[path = "iottwinmaker/op_update_workspace.rs"]
mod op_update_workspace;

fn client(context: &Context) -> Result<aws_sdk_iottwinmaker::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_iottwinmaker::Client>("aws_sdk_iottwinmaker", context.max_body_bytes(), || {
        let config = aws_sdk_iottwinmaker::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_iottwinmaker::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateEntity" | "create_entity" => true,
        "CreateScene" | "create_scene" => true,
        "CreateSyncJob" | "create_sync_job" => true,
        "CreateWorkspace" | "create_workspace" => true,
        "UpdateWorkspace" | "update_workspace" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateEntity" | "create_entity" => op_create_entity::invoke(context, input).await,
        "CreateScene" | "create_scene" => op_create_scene::invoke(context, input).await,
        "CreateSyncJob" | "create_sync_job" => op_create_sync_job::invoke(context, input).await,
        "CreateWorkspace" | "create_workspace" => op_create_workspace::invoke(context, input).await,
        "UpdateWorkspace" | "update_workspace" => op_update_workspace::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iottwinmaker"))),
    }
}
