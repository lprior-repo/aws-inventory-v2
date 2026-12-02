use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "kendra/op_create_index.rs"]
mod op_create_index;

fn client(context: &Context) -> Result<aws_sdk_kendra::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_kendra::Client>("aws_sdk_kendra", context.max_body_bytes(), || {
        let config = aws_sdk_kendra::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_kendra::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateIndex" | "create_index")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateIndex" | "create_index" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_index::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kendra"))),
    }
}
