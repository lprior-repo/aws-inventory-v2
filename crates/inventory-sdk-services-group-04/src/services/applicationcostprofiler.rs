use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "applicationcostprofiler/op_get_report_definition.rs"]
mod op_get_report_definition;
#[path = "applicationcostprofiler/op_list_report_definitions.rs"]
mod op_list_report_definitions;

fn client(context: &Context) -> Result<aws_sdk_applicationcostprofiler::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_applicationcostprofiler::Client>("aws_sdk_applicationcostprofiler", context.max_body_bytes(), || {
        let config = aws_sdk_applicationcostprofiler::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_applicationcostprofiler::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetReportDefinition" | "get_report_definition" | "ListReportDefinitions" | "list_report_definitions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetReportDefinition" | "get_report_definition" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_report_definition::invoke(context, input)); future.await }
        "ListReportDefinitions" | "list_report_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_report_definitions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "applicationcostprofiler"))),
    }
}
