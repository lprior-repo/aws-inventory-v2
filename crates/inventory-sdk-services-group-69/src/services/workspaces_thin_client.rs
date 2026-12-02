use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetDevice" | "get_device" | "GetEnvironment" | "get_environment" | "ListDevices" | "list_devices" | "ListEnvironments" | "list_environments" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDevice" | "get_device" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_device::invoke(context, input)); future.await }
        "GetEnvironment" | "get_environment" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_environment::invoke(context, input)); future.await }
        "ListDevices" | "list_devices" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_devices::invoke(context, input)); future.await }
        "ListEnvironments" | "list_environments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_environments::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "workspaces-thin-client"))),
    }
}
