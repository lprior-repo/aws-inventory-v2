use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cost_and_usage_report_service/op_describe_report_definitions.rs"]
mod op_describe_report_definitions;

fn client(context: &Context) -> Result<aws_sdk_costandusagereport::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_costandusagereport::Client>("aws_sdk_costandusagereport", context.max_body_bytes(), || {
        let config = aws_sdk_costandusagereport::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_costandusagereport::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeReportDefinitions" | "describe_report_definitions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeReportDefinitions" | "describe_report_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_report_definitions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cost-and-usage-report-service"))),
    }
}
