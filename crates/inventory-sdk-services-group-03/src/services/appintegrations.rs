use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetApplication" | "get_application" => true,
        "GetEventIntegration" | "get_event_integration" => true,
        "ListApplicationAssociations" | "list_application_associations" => true,
        "ListApplications" | "list_applications" => true,
        "ListDataIntegrationAssociations" | "list_data_integration_associations" => true,
        "ListDataIntegrations" | "list_data_integrations" => true,
        "ListEventIntegrationAssociations" | "list_event_integration_associations" => true,
        "ListEventIntegrations" | "list_event_integrations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetApplication" | "get_application" => op_get_application::invoke(context, input).await,
        "GetEventIntegration" | "get_event_integration" => op_get_event_integration::invoke(context, input).await,
        "ListApplicationAssociations" | "list_application_associations" => op_list_application_associations::invoke(context, input).await,
        "ListApplications" | "list_applications" => op_list_applications::invoke(context, input).await,
        "ListDataIntegrationAssociations" | "list_data_integration_associations" => op_list_data_integration_associations::invoke(context, input).await,
        "ListDataIntegrations" | "list_data_integrations" => op_list_data_integrations::invoke(context, input).await,
        "ListEventIntegrationAssociations" | "list_event_integration_associations" => op_list_event_integration_associations::invoke(context, input).await,
        "ListEventIntegrations" | "list_event_integrations" => op_list_event_integrations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appintegrations"))),
    }
}
