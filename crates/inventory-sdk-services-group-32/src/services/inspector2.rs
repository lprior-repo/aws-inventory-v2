use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListCisScanConfigurations" | "list_cis_scan_configurations" => true,
        "ListCodeSecurityIntegrations" | "list_code_security_integrations" => true,
        "ListCodeSecurityScanConfigurations" | "list_code_security_scan_configurations" => true,
        "ListConnectorScanConfigurations" | "list_connector_scan_configurations" => true,
        "ListConnectors" | "list_connectors" => true,
        "ListFilters" | "list_filters" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCisScanConfigurations" | "list_cis_scan_configurations" => op_list_cis_scan_configurations::invoke(context, input).await,
        "ListCodeSecurityIntegrations" | "list_code_security_integrations" => op_list_code_security_integrations::invoke(context, input).await,
        "ListCodeSecurityScanConfigurations" | "list_code_security_scan_configurations" => op_list_code_security_scan_configurations::invoke(context, input).await,
        "ListConnectorScanConfigurations" | "list_connector_scan_configurations" => op_list_connector_scan_configurations::invoke(context, input).await,
        "ListConnectors" | "list_connectors" => op_list_connectors::invoke(context, input).await,
        "ListFilters" | "list_filters" => op_list_filters::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "inspector2"))),
    }
}
