use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "applicationcostprofiler/op_put_report_definition.rs"]
mod op_put_report_definition;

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
    matches!(operation, "PutReportDefinition" | "put_report_definition")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "PutReportDefinition" | "put_report_definition" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_report_definition::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "applicationcostprofiler"))),
    }
}
