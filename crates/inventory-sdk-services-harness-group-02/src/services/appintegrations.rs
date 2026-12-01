use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "appintegrations/op_create_data_integration.rs"]
mod op_create_data_integration;
#[path = "appintegrations/op_create_data_integration_association.rs"]
mod op_create_data_integration_association;
#[path = "appintegrations/op_create_event_integration.rs"]
mod op_create_event_integration;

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
        "CreateDataIntegration" | "create_data_integration" => true,
        "CreateDataIntegrationAssociation" | "create_data_integration_association" => true,
        "CreateEventIntegration" | "create_event_integration" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDataIntegration" | "create_data_integration" => op_create_data_integration::invoke(context, input).await,
        "CreateDataIntegrationAssociation" | "create_data_integration_association" => op_create_data_integration_association::invoke(context, input).await,
        "CreateEventIntegration" | "create_event_integration" => op_create_event_integration::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appintegrations"))),
    }
}
