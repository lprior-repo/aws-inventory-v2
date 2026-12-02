use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListConnectors" | "list_connectors" | "ListDirectoryRegistrations" | "list_directory_registrations" | "ListServicePrincipalNames" | "list_service_principal_names" | "ListTemplateGroupAccessControlEntries" | "list_template_group_access_control_entries" | "ListTemplates" | "list_templates")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListConnectors" | "list_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connectors::invoke(context, input)); future.await }
        "ListDirectoryRegistrations" | "list_directory_registrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_directory_registrations::invoke(context, input)); future.await }
        "ListServicePrincipalNames" | "list_service_principal_names" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_service_principal_names::invoke(context, input)); future.await }
        "ListTemplateGroupAccessControlEntries" | "list_template_group_access_control_entries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_template_group_access_control_entries::invoke(context, input)); future.await }
        "ListTemplates" | "list_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_templates::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "pca-connector-ad"))),
    }
}
