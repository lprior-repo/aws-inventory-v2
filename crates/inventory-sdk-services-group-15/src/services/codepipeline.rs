use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "codepipeline/op_list_pipelines.rs"]
mod op_list_pipelines;
#[path = "codepipeline/op_list_webhooks.rs"]
mod op_list_webhooks;

fn client(context: &Context) -> Result<aws_sdk_codepipeline::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_codepipeline::Client>("aws_sdk_codepipeline", context.max_body_bytes(), || {
        let config = aws_sdk_codepipeline::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_codepipeline::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListPipelines" | "list_pipelines" | "ListWebhooks" | "list_webhooks")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListPipelines" | "list_pipelines" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_pipelines::invoke(context, input)); future.await }
        "ListWebhooks" | "list_webhooks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_webhooks::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codepipeline"))),
    }
}
