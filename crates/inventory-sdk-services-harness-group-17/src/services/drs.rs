use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "drs/op_initialize_service.rs"]
mod op_initialize_service;

fn client(context: &Context) -> Result<aws_sdk_drs::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_drs::Client>("aws_sdk_drs", context.max_body_bytes(), || {
        let config = aws_sdk_drs::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_drs::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "InitializeService" | "initialize_service")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "InitializeService" | "initialize_service" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_initialize_service::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "drs"))),
    }
}
