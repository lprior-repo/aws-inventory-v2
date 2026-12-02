use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "workspaces_instances/op_get_workspace_instance.rs"]
mod op_get_workspace_instance;
#[path = "workspaces_instances/op_list_workspace_instances.rs"]
mod op_list_workspace_instances;

fn client(context: &Context) -> Result<aws_sdk_workspacesinstances::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_workspacesinstances::Client>("aws_sdk_workspacesinstances", context.max_body_bytes(), || {
        let config = aws_sdk_workspacesinstances::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_workspacesinstances::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetWorkspaceInstance" | "get_workspace_instance" | "ListWorkspaceInstances" | "list_workspace_instances")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetWorkspaceInstance" | "get_workspace_instance" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_workspace_instance::invoke(context, input)); future.await }
        "ListWorkspaceInstances" | "list_workspace_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workspace_instances::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "workspaces-instances"))),
    }
}
