use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cognito_sync/op_list_identity_pool_usage.rs"]
mod op_list_identity_pool_usage;

fn client(context: &Context) -> Result<aws_sdk_cognitosync::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cognitosync::Client>("aws_sdk_cognitosync", context.max_body_bytes(), || {
        let config = aws_sdk_cognitosync::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cognitosync::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListIdentityPoolUsage" | "list_identity_pool_usage")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListIdentityPoolUsage" | "list_identity_pool_usage" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_identity_pool_usage::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cognito-sync"))),
    }
}
