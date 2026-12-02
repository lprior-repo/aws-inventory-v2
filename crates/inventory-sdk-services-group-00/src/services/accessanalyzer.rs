use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetAnalyzer" | "get_analyzer" | "GetArchiveRule" | "get_archive_rule" | "ListAnalyzers" | "list_analyzers" | "ListArchiveRules" | "list_archive_rules")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAnalyzer" | "get_analyzer" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_analyzer::invoke(context, input)); future.await }
        "GetArchiveRule" | "get_archive_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_archive_rule::invoke(context, input)); future.await }
        "ListAnalyzers" | "list_analyzers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_analyzers::invoke(context, input)); future.await }
        "ListArchiveRules" | "list_archive_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_archive_rules::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "accessanalyzer"))),
    }
}
