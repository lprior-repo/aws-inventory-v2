use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "workspaces_web/op_create_portal.rs"]
mod op_create_portal;

fn client(context: &Context) -> Result<aws_sdk_workspacesweb::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_workspacesweb::Client>("aws_sdk_workspacesweb", context.max_body_bytes(), || {
        let config = aws_sdk_workspacesweb::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_workspacesweb::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreatePortal" | "create_portal")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreatePortal" | "create_portal" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_portal::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "workspaces-web"))),
    }
}
