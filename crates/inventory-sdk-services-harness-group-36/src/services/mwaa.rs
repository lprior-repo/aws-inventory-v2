use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "mwaa/op_create_environment.rs"]
mod op_create_environment;

fn client(context: &Context) -> Result<aws_sdk_mwaa::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mwaa::Client>("aws_sdk_mwaa", context.max_body_bytes(), || {
        let config = aws_sdk_mwaa::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mwaa::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateEnvironment" | "create_environment")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateEnvironment" | "create_environment" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_environment::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mwaa"))),
    }
}
