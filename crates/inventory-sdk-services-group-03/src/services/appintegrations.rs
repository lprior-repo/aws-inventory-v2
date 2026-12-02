use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "appintegrations/op_get_application.rs"]
mod op_get_application;
#[path = "appintegrations/op_get_event_integration.rs"]
mod op_get_event_integration;
#[path = "appintegrations/op_list_application_associations.rs"]
mod op_list_application_associations;
#[path = "appintegrations/op_list_applications.rs"]
mod op_list_applications;
#[path = "appintegrations/op_list_data_integration_associations.rs"]
mod op_list_data_integration_associations;
#[path = "appintegrations/op_list_data_integrations.rs"]
mod op_list_data_integrations;
#[path = "appintegrations/op_list_event_integration_associations.rs"]
mod op_list_event_integration_associations;
#[path = "appintegrations/op_list_event_integrations.rs"]
mod op_list_event_integrations;

fn client(context: &Context) -> Result<aws_sdk_appintegrations::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_appintegrations::Client>("aws_sdk_appintegrations", context.max_body_bytes(), || {
        let config = aws_sdk_appintegrations::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_appintegrations::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetApplication" | "get_application" | "GetEventIntegration" | "get_event_integration" | "ListApplicationAssociations" | "list_application_associations" | "ListApplications" | "list_applications" | "ListDataIntegrationAssociations" | "list_data_integration_associations" | "ListDataIntegrations" | "list_data_integrations" | "ListEventIntegrationAssociations" | "list_event_integration_associations" | "ListEventIntegrations" | "list_event_integrations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetApplication" | "get_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_application::invoke(context, input)); future.await }
        "GetEventIntegration" | "get_event_integration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_event_integration::invoke(context, input)); future.await }
        "ListApplicationAssociations" | "list_application_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_application_associations::invoke(context, input)); future.await }
        "ListApplications" | "list_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_applications::invoke(context, input)); future.await }
        "ListDataIntegrationAssociations" | "list_data_integration_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_integration_associations::invoke(context, input)); future.await }
        "ListDataIntegrations" | "list_data_integrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_integrations::invoke(context, input)); future.await }
        "ListEventIntegrationAssociations" | "list_event_integration_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_integration_associations::invoke(context, input)); future.await }
        "ListEventIntegrations" | "list_event_integrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_integrations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appintegrations"))),
    }
}
