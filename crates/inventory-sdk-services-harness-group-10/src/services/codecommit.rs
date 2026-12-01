use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "codecommit/op_create_approval_rule_template.rs"]
mod op_create_approval_rule_template;
#[path = "codecommit/op_create_repository.rs"]
mod op_create_repository;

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
        "CreateApprovalRuleTemplate" | "create_approval_rule_template" => true,
        "CreateRepository" | "create_repository" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApprovalRuleTemplate" | "create_approval_rule_template" => op_create_approval_rule_template::invoke(context, input).await,
        "CreateRepository" | "create_repository" => op_create_repository::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codecommit"))),
    }
}
