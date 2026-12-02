use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "waf/op_create_ip_set.rs"]
mod op_create_ip_set;
#[path = "waf/op_get_change_token.rs"]
mod op_get_change_token;

fn client(context: &Context) -> Result<aws_sdk_waf::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_waf::Client>("aws_sdk_waf", context.max_body_bytes(), || {
        let config = aws_sdk_waf::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_waf::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateIPSet" | "create_ip_set" | "GetChangeToken" | "get_change_token")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateIPSet" | "create_ip_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_ip_set::invoke(context, input)); future.await }
        "GetChangeToken" | "get_change_token" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_change_token::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "waf"))),
    }
}
