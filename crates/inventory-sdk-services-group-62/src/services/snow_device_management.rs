use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "snow_device_management/op_list_devices.rs"]
mod op_list_devices;
#[path = "snow_device_management/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "snow_device_management/op_list_tasks.rs"]
mod op_list_tasks;

fn client(context: &Context) -> Result<aws_sdk_snowdevicemanagement::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_snowdevicemanagement::Client>("aws_sdk_snowdevicemanagement", context.max_body_bytes(), || {
        let config = aws_sdk_snowdevicemanagement::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_snowdevicemanagement::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListDevices" | "list_devices" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListTasks" | "list_tasks" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDevices" | "list_devices" => op_list_devices::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListTasks" | "list_tasks" => op_list_tasks::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "snow-device-management"))),
    }
}
