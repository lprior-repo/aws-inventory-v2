use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "codeguru_reviewer/op_describe_repository_association.rs"]
mod op_describe_repository_association;
#[path = "codeguru_reviewer/op_list_repository_associations.rs"]
mod op_list_repository_associations;

fn client(context: &Context) -> Result<aws_sdk_codegurureviewer::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_codegurureviewer::Client>("aws_sdk_codegurureviewer", context.max_body_bytes(), || {
        let config = aws_sdk_codegurureviewer::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_codegurureviewer::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeRepositoryAssociation" | "describe_repository_association" => true,
        "ListRepositoryAssociations" | "list_repository_associations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeRepositoryAssociation" | "describe_repository_association" => op_describe_repository_association::invoke(context, input).await,
        "ListRepositoryAssociations" | "list_repository_associations" => op_list_repository_associations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codeguru-reviewer"))),
    }
}
