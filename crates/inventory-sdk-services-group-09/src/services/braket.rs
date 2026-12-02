use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "braket/op_search_spending_limits.rs"]
mod op_search_spending_limits;

fn client(context: &Context) -> Result<aws_sdk_braket::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_braket::Client>("aws_sdk_braket", context.max_body_bytes(), || {
        let config = aws_sdk_braket::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_braket::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "SearchSpendingLimits" | "search_spending_limits")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "SearchSpendingLimits" | "search_spending_limits" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_search_spending_limits::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "braket"))),
    }
}
