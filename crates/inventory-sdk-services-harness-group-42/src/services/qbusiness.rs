use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "qbusiness/op_create_application.rs"]
mod op_create_application;
#[path = "qbusiness/op_create_index.rs"]
mod op_create_index;

fn client(context: &Context) -> Result<aws_sdk_qbusiness::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_qbusiness::Client>("aws_sdk_qbusiness", context.max_body_bytes(), || {
        let config = aws_sdk_qbusiness::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_qbusiness::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateApplication" | "create_application" | "CreateIndex" | "create_index")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_application::invoke(context, input)); future.await }
        "CreateIndex" | "create_index" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_index::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "qbusiness"))),
    }
}
