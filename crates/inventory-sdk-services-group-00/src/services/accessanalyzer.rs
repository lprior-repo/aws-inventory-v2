use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "accessanalyzer/op_get_analyzer.rs"]
mod op_get_analyzer;
#[path = "accessanalyzer/op_get_archive_rule.rs"]
mod op_get_archive_rule;
#[path = "accessanalyzer/op_list_analyzers.rs"]
mod op_list_analyzers;
#[path = "accessanalyzer/op_list_archive_rules.rs"]
mod op_list_archive_rules;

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
        "GetAnalyzer" | "get_analyzer" => true,
        "GetArchiveRule" | "get_archive_rule" => true,
        "ListAnalyzers" | "list_analyzers" => true,
        "ListArchiveRules" | "list_archive_rules" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAnalyzer" | "get_analyzer" => op_get_analyzer::invoke(context, input).await,
        "GetArchiveRule" | "get_archive_rule" => op_get_archive_rule::invoke(context, input).await,
        "ListAnalyzers" | "list_analyzers" => op_list_analyzers::invoke(context, input).await,
        "ListArchiveRules" | "list_archive_rules" => op_list_archive_rules::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "accessanalyzer"))),
    }
}
