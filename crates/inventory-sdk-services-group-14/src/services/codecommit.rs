use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "codecommit/op_get_repository.rs"]
mod op_get_repository;
#[path = "codecommit/op_list_approval_rule_templates.rs"]
mod op_list_approval_rule_templates;
#[path = "codecommit/op_list_branches.rs"]
mod op_list_branches;
#[path = "codecommit/op_list_repositories.rs"]
mod op_list_repositories;

fn client(context: &Context) -> Result<aws_sdk_codecommit::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_codecommit::Client>("aws_sdk_codecommit", context.max_body_bytes(), || {
        let config = aws_sdk_codecommit::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_codecommit::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetRepository" | "get_repository" => true,
        "ListApprovalRuleTemplates" | "list_approval_rule_templates" => true,
        "ListBranches" | "list_branches" => true,
        "ListRepositories" | "list_repositories" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetRepository" | "get_repository" => op_get_repository::invoke(context, input).await,
        "ListApprovalRuleTemplates" | "list_approval_rule_templates" => op_list_approval_rule_templates::invoke(context, input).await,
        "ListBranches" | "list_branches" => op_list_branches::invoke(context, input).await,
        "ListRepositories" | "list_repositories" => op_list_repositories::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codecommit"))),
    }
}
