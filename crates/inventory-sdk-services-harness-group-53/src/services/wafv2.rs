use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "wafv2/op_create_regex_pattern_set.rs"]
mod op_create_regex_pattern_set;

fn client(context: &Context) -> Result<aws_sdk_wafv2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_wafv2::Client>("aws_sdk_wafv2", context.max_body_bytes(), || {
        let config = aws_sdk_wafv2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_wafv2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateRegexPatternSet" | "create_regex_pattern_set" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateRegexPatternSet" | "create_regex_pattern_set" => op_create_regex_pattern_set::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "wafv2"))),
    }
}
