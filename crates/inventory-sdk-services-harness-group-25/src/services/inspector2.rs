use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "inspector2/op_create_cis_scan_configuration.rs"]
mod op_create_cis_scan_configuration;
#[path = "inspector2/op_create_filter.rs"]
mod op_create_filter;

fn client(context: &Context) -> Result<aws_sdk_inspector2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_inspector2::Client>("aws_sdk_inspector2", context.max_body_bytes(), || {
        let config = aws_sdk_inspector2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_inspector2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateCisScanConfiguration" | "create_cis_scan_configuration" | "CreateFilter" | "create_filter")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCisScanConfiguration" | "create_cis_scan_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cis_scan_configuration::invoke(context, input)); future.await }
        "CreateFilter" | "create_filter" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_filter::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "inspector2"))),
    }
}
