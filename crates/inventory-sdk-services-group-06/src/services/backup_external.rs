use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "backup_external/op_list_appliances.rs"]
mod op_list_appliances;
#[path = "backup_external/op_list_nodes.rs"]
mod op_list_nodes;
#[path = "backup_external/op_list_resource_providers.rs"]
mod op_list_resource_providers;
#[path = "backup_external/op_list_resource_targets.rs"]
mod op_list_resource_targets;

fn client(context: &Context) -> Result<aws_sdk_backupexternal::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_backupexternal::Client>("aws_sdk_backupexternal", context.max_body_bytes(), || {
        let config = aws_sdk_backupexternal::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_backupexternal::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListAppliances" | "list_appliances" | "ListNodes" | "list_nodes" | "ListResourceProviders" | "list_resource_providers" | "ListResourceTargets" | "list_resource_targets")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAppliances" | "list_appliances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_appliances::invoke(context, input)); future.await }
        "ListNodes" | "list_nodes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_nodes::invoke(context, input)); future.await }
        "ListResourceProviders" | "list_resource_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_providers::invoke(context, input)); future.await }
        "ListResourceTargets" | "list_resource_targets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_targets::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "backup-external"))),
    }
}
