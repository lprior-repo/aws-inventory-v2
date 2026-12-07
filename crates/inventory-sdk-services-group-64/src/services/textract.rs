use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_get_adapter;
mod op_get_adapter_version;
mod op_list_adapter_versions;
mod op_list_adapters;
mod op_list_projects;

fn client(context: &Context) -> Result<aws_sdk_textract::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_textract::Client>("aws_sdk_textract", context.max_body_bytes(), || {
        let config = aws_sdk_textract::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_textract::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetAdapter" | "get_adapter" | "GetAdapterVersion" | "get_adapter_version" | "ListAdapterVersions" | "list_adapter_versions" | "ListAdapters" | "list_adapters" | "ListProjects" | "list_projects")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAdapter" | "get_adapter" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_adapter::invoke(context, input)); future.await }
        "GetAdapterVersion" | "get_adapter_version" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_adapter_version::invoke(context, input)); future.await }
        "ListAdapterVersions" | "list_adapter_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_adapter_versions::invoke(context, input)); future.await }
        "ListAdapters" | "list_adapters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_adapters::invoke(context, input)); future.await }
        "ListProjects" | "list_projects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_projects::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "textract"))),
    }
}
