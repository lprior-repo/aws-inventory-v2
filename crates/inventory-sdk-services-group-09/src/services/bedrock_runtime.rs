use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "bedrock_runtime/op_list_async_invokes.rs"]
mod op_list_async_invokes;

fn client(context: &Context) -> Result<aws_sdk_bedrockruntime::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_bedrockruntime::Client>("aws_sdk_bedrockruntime", context.max_body_bytes(), || {
        let config = aws_sdk_bedrockruntime::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_bedrockruntime::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListAsyncInvokes" | "list_async_invokes")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAsyncInvokes" | "list_async_invokes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_async_invokes::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bedrock-runtime"))),
    }
}
