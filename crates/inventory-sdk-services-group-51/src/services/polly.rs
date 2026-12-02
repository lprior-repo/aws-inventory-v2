use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "polly/op_list_lexicons.rs"]
mod op_list_lexicons;

fn client(context: &Context) -> Result<aws_sdk_polly::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_polly::Client>("aws_sdk_polly", context.max_body_bytes(), || {
        let config = aws_sdk_polly::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_polly::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListLexicons" | "list_lexicons")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListLexicons" | "list_lexicons" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_lexicons::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "polly"))),
    }
}
