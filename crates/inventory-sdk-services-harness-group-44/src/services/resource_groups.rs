use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "resource_groups/op_create_group.rs"]
mod op_create_group;
#[path = "resource_groups/op_start_tag_sync_task.rs"]
mod op_start_tag_sync_task;

fn client(context: &Context) -> Result<aws_sdk_resourcegroups::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_resourcegroups::Client>("aws_sdk_resourcegroups", context.max_body_bytes(), || {
        let config = aws_sdk_resourcegroups::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_resourcegroups::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateGroup" | "create_group" => true,
        "StartTagSyncTask" | "start_tag_sync_task" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateGroup" | "create_group" => op_create_group::invoke(context, input).await,
        "StartTagSyncTask" | "start_tag_sync_task" => op_start_tag_sync_task::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "resource-groups"))),
    }
}
