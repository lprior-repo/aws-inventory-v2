use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "resource_explorer_2/op_create_resource_explorer_setup.rs"]
mod op_create_resource_explorer_setup;

fn client(context: &Context) -> Result<aws_sdk_resourceexplorer2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_resourceexplorer2::Client>("aws_sdk_resourceexplorer2", context.max_body_bytes(), || {
        let config = aws_sdk_resourceexplorer2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_resourceexplorer2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateResourceExplorerSetup" | "create_resource_explorer_setup")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateResourceExplorerSetup" | "create_resource_explorer_setup" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_resource_explorer_setup::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "resource-explorer-2"))),
    }
}
