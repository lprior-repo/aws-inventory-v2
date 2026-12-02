use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListCollectors" | "list_collectors" | "ListEnvironments" | "list_environments" | "ListIntegrations" | "list_integrations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCollectors" | "list_collectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_collectors::invoke(context, input)); future.await }
        "ListEnvironments" | "list_environments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_environments::invoke(context, input)); future.await }
        "ListIntegrations" | "list_integrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_integrations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "continuum"))),
    }
}
