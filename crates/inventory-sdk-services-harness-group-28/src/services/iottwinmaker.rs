use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateEntity" | "create_entity" | "CreateScene" | "create_scene" | "CreateSyncJob" | "create_sync_job" | "CreateWorkspace" | "create_workspace" | "UpdateWorkspace" | "update_workspace")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateEntity" | "create_entity" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_entity::invoke(context, input)); future.await }
        "CreateScene" | "create_scene" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_scene::invoke(context, input)); future.await }
        "CreateSyncJob" | "create_sync_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_sync_job::invoke(context, input)); future.await }
        "CreateWorkspace" | "create_workspace" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_workspace::invoke(context, input)); future.await }
        "UpdateWorkspace" | "update_workspace" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_update_workspace::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iottwinmaker"))),
    }
}
