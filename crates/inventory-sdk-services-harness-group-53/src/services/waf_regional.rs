use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "waf_regional/op_create_ip_set.rs"]
mod op_create_ip_set;
#[path = "waf_regional/op_create_rate_based_rule.rs"]
mod op_create_rate_based_rule;
#[path = "waf_regional/op_create_rule.rs"]
mod op_create_rule;
#[path = "waf_regional/op_create_xss_match_set.rs"]
mod op_create_xss_match_set;
#[path = "waf_regional/op_get_change_token.rs"]
mod op_get_change_token;

fn client(context: &Context) -> Result<aws_sdk_wafregional::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_wafregional::Client>("aws_sdk_wafregional", context.max_body_bytes(), || {
        let config = aws_sdk_wafregional::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_wafregional::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateIPSet" | "create_ip_set" | "CreateRateBasedRule" | "create_rate_based_rule" | "CreateRule" | "create_rule" | "CreateXssMatchSet" | "create_xss_match_set" | "GetChangeToken" | "get_change_token")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateIPSet" | "create_ip_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_ip_set::invoke(context, input)); future.await }
        "CreateRateBasedRule" | "create_rate_based_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_rate_based_rule::invoke(context, input)); future.await }
        "CreateRule" | "create_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_rule::invoke(context, input)); future.await }
        "CreateXssMatchSet" | "create_xss_match_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_xss_match_set::invoke(context, input)); future.await }
        "GetChangeToken" | "get_change_token" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_change_token::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "waf-regional"))),
    }
}
