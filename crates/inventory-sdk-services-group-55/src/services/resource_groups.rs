use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "resource_groups/op_get_tags.rs"]
mod op_get_tags;
#[path = "resource_groups/op_list_groups.rs"]
mod op_list_groups;
#[path = "resource_groups/op_list_tag_sync_tasks.rs"]
mod op_list_tag_sync_tasks;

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
    matches!(operation, "GetTags" | "get_tags" | "ListGroups" | "list_groups" | "ListTagSyncTasks" | "list_tag_sync_tasks")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetTags" | "get_tags" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_tags::invoke(context, input)); future.await }
        "ListGroups" | "list_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_groups::invoke(context, input)); future.await }
        "ListTagSyncTasks" | "list_tag_sync_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tag_sync_tasks::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "resource-groups"))),
    }
}
