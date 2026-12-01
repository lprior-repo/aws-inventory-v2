use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "continuum/op_list_collectors.rs"]
mod op_list_collectors;
#[path = "continuum/op_list_environments.rs"]
mod op_list_environments;
#[path = "continuum/op_list_integrations.rs"]
mod op_list_integrations;

fn client(context: &Context) -> Result<aws_sdk_continuum::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_continuum::Client>("aws_sdk_continuum", context.max_body_bytes(), || {
        let config = aws_sdk_continuum::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_continuum::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListCollectors" | "list_collectors" => true,
        "ListEnvironments" | "list_environments" => true,
        "ListIntegrations" | "list_integrations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCollectors" | "list_collectors" => op_list_collectors::invoke(context, input).await,
        "ListEnvironments" | "list_environments" => op_list_environments::invoke(context, input).await,
        "ListIntegrations" | "list_integrations" => op_list_integrations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "continuum"))),
    }
}
