use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetRepository" | "get_repository" | "ListApprovalRuleTemplates" | "list_approval_rule_templates" | "ListBranches" | "list_branches" | "ListRepositories" | "list_repositories")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetRepository" | "get_repository" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_repository::invoke(context, input)); future.await }
        "ListApprovalRuleTemplates" | "list_approval_rule_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_approval_rule_templates::invoke(context, input)); future.await }
        "ListBranches" | "list_branches" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_branches::invoke(context, input)); future.await }
        "ListRepositories" | "list_repositories" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_repositories::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codecommit"))),
    }
}
