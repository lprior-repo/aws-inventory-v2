use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "amplify/op_get_app.rs"]
mod op_get_app;
#[path = "amplify/op_get_branch.rs"]
mod op_get_branch;
#[path = "amplify/op_list_apps.rs"]
mod op_list_apps;
#[path = "amplify/op_list_branches.rs"]
mod op_list_branches;
#[path = "amplify/op_list_domain_associations.rs"]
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
    match operation {
        "GetApp" | "get_app" => true,
        "GetBranch" | "get_branch" => true,
        "ListApps" | "list_apps" => true,
        "ListBranches" | "list_branches" => true,
        "ListDomainAssociations" | "list_domain_associations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetApp" | "get_app" => op_get_app::invoke(context, input).await,
        "GetBranch" | "get_branch" => op_get_branch::invoke(context, input).await,
        "ListApps" | "list_apps" => op_list_apps::invoke(context, input).await,
        "ListBranches" | "list_branches" => op_list_branches::invoke(context, input).await,
        "ListDomainAssociations" | "list_domain_associations" => op_list_domain_associations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "amplify"))),
    }
}
