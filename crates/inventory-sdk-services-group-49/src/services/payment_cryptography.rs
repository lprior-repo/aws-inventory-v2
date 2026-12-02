use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "payment_cryptography/op_get_alias.rs"]
mod op_get_alias;
#[path = "payment_cryptography/op_list_aliases.rs"]
mod op_list_aliases;
#[path = "payment_cryptography/op_list_keys.rs"]
mod op_list_keys;

fn client(context: &Context) -> Result<aws_sdk_paymentcryptography::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_paymentcryptography::Client>("aws_sdk_paymentcryptography", context.max_body_bytes(), || {
        let config = aws_sdk_paymentcryptography::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_paymentcryptography::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetAlias" | "get_alias" | "ListAliases" | "list_aliases" | "ListKeys" | "list_keys")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAlias" | "get_alias" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_alias::invoke(context, input)); future.await }
        "ListAliases" | "list_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_aliases::invoke(context, input)); future.await }
        "ListKeys" | "list_keys" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_keys::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "payment-cryptography"))),
    }
}
