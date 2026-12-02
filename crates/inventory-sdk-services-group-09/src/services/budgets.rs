use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "budgets/op_describe_budgets.rs"]
mod op_describe_budgets;

fn client(context: &Context) -> Result<aws_sdk_budgets::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_budgets::Client>("aws_sdk_budgets", context.max_body_bytes(), || {
        let config = aws_sdk_budgets::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_budgets::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeBudgets" | "describe_budgets")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeBudgets" | "describe_budgets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_budgets::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "budgets"))),
    }
}
