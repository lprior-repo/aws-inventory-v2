use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "chime/op_list_accounts.rs"]
mod op_list_accounts;

fn client(context: &Context) -> Result<aws_sdk_chime::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_chime::Client>("aws_sdk_chime", context.max_body_bytes(), || {
        let config = aws_sdk_chime::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_chime::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListAccounts" | "list_accounts")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAccounts" | "list_accounts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_accounts::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "chime"))),
    }
}
