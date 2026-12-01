use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "accessanalyzer/op_create_analyzer.rs"]
mod op_create_analyzer;
#[path = "accessanalyzer/op_create_archive_rule.rs"]
mod op_create_archive_rule;

fn client(context: &Context) -> Result<aws_sdk_accessanalyzer::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_accessanalyzer::Client>("aws_sdk_accessanalyzer", context.max_body_bytes(), || {
        let config = aws_sdk_accessanalyzer::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_accessanalyzer::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateAnalyzer" | "create_analyzer" => true,
        "CreateArchiveRule" | "create_archive_rule" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAnalyzer" | "create_analyzer" => op_create_analyzer::invoke(context, input).await,
        "CreateArchiveRule" | "create_archive_rule" => op_create_archive_rule::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "accessanalyzer"))),
    }
}
