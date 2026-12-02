use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "codeguru_reviewer/op_associate_repository.rs"]
mod op_associate_repository;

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
    matches!(operation, "AssociateRepository" | "associate_repository")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AssociateRepository" | "associate_repository" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_associate_repository::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codeguru-reviewer"))),
    }
}
