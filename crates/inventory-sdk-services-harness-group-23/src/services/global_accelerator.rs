use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "global_accelerator/op_create_accelerator.rs"]
mod op_create_accelerator;
#[path = "global_accelerator/op_create_endpoint_group.rs"]
mod op_create_endpoint_group;
#[path = "global_accelerator/op_create_listener.rs"]
mod op_create_listener;

fn client(context: &Context) -> Result<aws_sdk_globalaccelerator::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_globalaccelerator::Client>("aws_sdk_globalaccelerator", context.max_body_bytes(), || {
        let config = aws_sdk_globalaccelerator::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_globalaccelerator::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateAccelerator" | "create_accelerator" => true,
        "CreateEndpointGroup" | "create_endpoint_group" => true,
        "CreateListener" | "create_listener" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAccelerator" | "create_accelerator" => op_create_accelerator::invoke(context, input).await,
        "CreateEndpointGroup" | "create_endpoint_group" => op_create_endpoint_group::invoke(context, input).await,
        "CreateListener" | "create_listener" => op_create_listener::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "global-accelerator"))),
    }
}
