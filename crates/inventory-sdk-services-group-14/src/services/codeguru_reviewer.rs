use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeRepositoryAssociation" | "describe_repository_association" | "ListRepositoryAssociations" | "list_repository_associations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeRepositoryAssociation" | "describe_repository_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_repository_association::invoke(context, input)); future.await }
        "ListRepositoryAssociations" | "list_repository_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_repository_associations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codeguru-reviewer"))),
    }
}
