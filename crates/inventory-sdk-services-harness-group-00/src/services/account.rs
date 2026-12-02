use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "account/op_put_account_name.rs"]
mod op_put_account_name;

fn client(context: &Context) -> Result<aws_sdk_account::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_account::Client>("aws_sdk_account", context.max_body_bytes(), || {
        let config = aws_sdk_account::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_account::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "PutAccountName" | "put_account_name")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "PutAccountName" | "put_account_name" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_account_name::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "account"))),
    }
}
