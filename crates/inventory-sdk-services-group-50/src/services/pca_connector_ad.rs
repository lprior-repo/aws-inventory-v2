use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "pca_connector_ad/op_list_connectors.rs"]
mod op_list_connectors;
#[path = "pca_connector_ad/op_list_directory_registrations.rs"]
mod op_list_directory_registrations;
#[path = "pca_connector_ad/op_list_service_principal_names.rs"]
mod op_list_service_principal_names;
#[path = "pca_connector_ad/op_list_template_group_access_control_entries.rs"]
mod op_list_template_group_access_control_entries;
#[path = "pca_connector_ad/op_list_templates.rs"]
mod op_list_templates;

fn client(context: &Context) -> Result<aws_sdk_pcaconnectorad::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_pcaconnectorad::Client>("aws_sdk_pcaconnectorad", context.max_body_bytes(), || {
        let config = aws_sdk_pcaconnectorad::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_pcaconnectorad::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListConnectors" | "list_connectors" => true,
        "ListDirectoryRegistrations" | "list_directory_registrations" => true,
        "ListServicePrincipalNames" | "list_service_principal_names" => true,
        "ListTemplateGroupAccessControlEntries" | "list_template_group_access_control_entries" => true,
        "ListTemplates" | "list_templates" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListConnectors" | "list_connectors" => op_list_connectors::invoke(context, input).await,
        "ListDirectoryRegistrations" | "list_directory_registrations" => op_list_directory_registrations::invoke(context, input).await,
        "ListServicePrincipalNames" | "list_service_principal_names" => op_list_service_principal_names::invoke(context, input).await,
        "ListTemplateGroupAccessControlEntries" | "list_template_group_access_control_entries" => op_list_template_group_access_control_entries::invoke(context, input).await,
        "ListTemplates" | "list_templates" => op_list_templates::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "pca-connector-ad"))),
    }
}
