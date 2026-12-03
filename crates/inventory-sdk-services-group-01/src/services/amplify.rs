use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_get_app;
mod op_get_branch;
mod op_list_apps;
mod op_list_branches;
mod op_list_domain_associations;

fn client(context: &Context) -> Result<aws_sdk_amplify::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_amplify::Client>("aws_sdk_amplify", context.max_body_bytes(), || {
        let config = aws_sdk_amplify::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_amplify::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetApp" | "get_app" | "GetBranch" | "get_branch" | "ListApps" | "list_apps" | "ListBranches" | "list_branches" | "ListDomainAssociations" | "list_domain_associations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetApp" | "get_app" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_app::invoke(context, input)); future.await }
        "GetBranch" | "get_branch" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_branch::invoke(context, input)); future.await }
        "ListApps" | "list_apps" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_apps::invoke(context, input)); future.await }
        "ListBranches" | "list_branches" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_branches::invoke(context, input)); future.await }
        "ListDomainAssociations" | "list_domain_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_domain_associations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "amplify"))),
    }
}
