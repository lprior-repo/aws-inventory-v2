use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "lambda_web/op_list_web_functions.rs"]
mod op_list_web_functions;

fn client(context: &Context) -> Result<aws_sdk_lambdaweb::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_lambdaweb::Client>("aws_sdk_lambdaweb", context.max_body_bytes(), || {
        let config = aws_sdk_lambdaweb::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_lambdaweb::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListWebFunctions" | "list_web_functions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListWebFunctions" | "list_web_functions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_web_functions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lambda-web"))),
    }
}
