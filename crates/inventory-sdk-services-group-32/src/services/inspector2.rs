use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "inspector2/op_list_cis_scan_configurations.rs"]
mod op_list_cis_scan_configurations;
#[path = "inspector2/op_list_code_security_integrations.rs"]
mod op_list_code_security_integrations;
#[path = "inspector2/op_list_code_security_scan_configurations.rs"]
mod op_list_code_security_scan_configurations;
#[path = "inspector2/op_list_connector_scan_configurations.rs"]
mod op_list_connector_scan_configurations;
#[path = "inspector2/op_list_connectors.rs"]
mod op_list_connectors;
#[path = "inspector2/op_list_filters.rs"]
mod op_list_filters;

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
    matches!(operation, "ListCisScanConfigurations" | "list_cis_scan_configurations" | "ListCodeSecurityIntegrations" | "list_code_security_integrations" | "ListCodeSecurityScanConfigurations" | "list_code_security_scan_configurations" | "ListConnectorScanConfigurations" | "list_connector_scan_configurations" | "ListConnectors" | "list_connectors" | "ListFilters" | "list_filters")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCisScanConfigurations" | "list_cis_scan_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cis_scan_configurations::invoke(context, input)); future.await }
        "ListCodeSecurityIntegrations" | "list_code_security_integrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_code_security_integrations::invoke(context, input)); future.await }
        "ListCodeSecurityScanConfigurations" | "list_code_security_scan_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_code_security_scan_configurations::invoke(context, input)); future.await }
        "ListConnectorScanConfigurations" | "list_connector_scan_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connector_scan_configurations::invoke(context, input)); future.await }
        "ListConnectors" | "list_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connectors::invoke(context, input)); future.await }
        "ListFilters" | "list_filters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_filters::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "inspector2"))),
    }
}
