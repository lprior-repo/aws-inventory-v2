use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "iottwinmaker/op_get_workspace.rs"]
mod op_get_workspace;
#[path = "iottwinmaker/op_list_entities.rs"]
mod op_list_entities;
#[path = "iottwinmaker/op_list_scenes.rs"]
mod op_list_scenes;
#[path = "iottwinmaker/op_list_sync_jobs.rs"]
mod op_list_sync_jobs;
#[path = "iottwinmaker/op_list_workspaces.rs"]
mod op_list_workspaces;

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
        "GetWorkspace" | "get_workspace" => true,
        "ListEntities" | "list_entities" => true,
        "ListScenes" | "list_scenes" => true,
        "ListSyncJobs" | "list_sync_jobs" => true,
        "ListWorkspaces" | "list_workspaces" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetWorkspace" | "get_workspace" => op_get_workspace::invoke(context, input).await,
        "ListEntities" | "list_entities" => op_list_entities::invoke(context, input).await,
        "ListScenes" | "list_scenes" => op_list_scenes::invoke(context, input).await,
        "ListSyncJobs" | "list_sync_jobs" => op_list_sync_jobs::invoke(context, input).await,
        "ListWorkspaces" | "list_workspaces" => op_list_workspaces::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iottwinmaker"))),
    }
}
