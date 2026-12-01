use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "workspaces_thin_client/op_get_device.rs"]
mod op_get_device;
#[path = "workspaces_thin_client/op_get_environment.rs"]
mod op_get_environment;
#[path = "workspaces_thin_client/op_list_devices.rs"]
mod op_list_devices;
#[path = "workspaces_thin_client/op_list_environments.rs"]
mod op_list_environments;
#[path = "workspaces_thin_client/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_workspacesthinclient::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_workspacesthinclient::Client>("aws_sdk_workspacesthinclient", context.max_body_bytes(), || {
        let config = aws_sdk_workspacesthinclient::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_workspacesthinclient::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetDevice" | "get_device" => true,
        "GetEnvironment" | "get_environment" => true,
        "ListDevices" | "list_devices" => true,
        "ListEnvironments" | "list_environments" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDevice" | "get_device" => op_get_device::invoke(context, input).await,
        "GetEnvironment" | "get_environment" => op_get_environment::invoke(context, input).await,
        "ListDevices" | "list_devices" => op_list_devices::invoke(context, input).await,
        "ListEnvironments" | "list_environments" => op_list_environments::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "workspaces-thin-client"))),
    }
}
