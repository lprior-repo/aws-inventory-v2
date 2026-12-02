use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListDevices" | "list_devices" | "ListTagsForResource" | "list_tags_for_resource" | "ListTasks" | "list_tasks")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDevices" | "list_devices" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_devices::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListTasks" | "list_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tasks::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "snow-device-management"))),
    }
}
