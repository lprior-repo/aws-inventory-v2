use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "workspaces_instances/op_create_workspace_instance.rs"]
mod op_create_workspace_instance;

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
    matches!(operation, "CreateWorkspaceInstance" | "create_workspace_instance")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateWorkspaceInstance" | "create_workspace_instance" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_workspace_instance::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "workspaces-instances"))),
    }
}
