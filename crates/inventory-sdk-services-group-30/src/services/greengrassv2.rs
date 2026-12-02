use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "greengrassv2/op_describe_component.rs"]
mod op_describe_component;
#[path = "greengrassv2/op_list_client_devices_associated_with_core_device.rs"]
mod op_list_client_devices_associated_with_core_device;
#[path = "greengrassv2/op_list_component_versions.rs"]
mod op_list_component_versions;
#[path = "greengrassv2/op_list_components.rs"]
mod op_list_components;
#[path = "greengrassv2/op_list_core_devices.rs"]
mod op_list_core_devices;
#[path = "greengrassv2/op_list_deployments.rs"]
mod op_list_deployments;

fn client(context: &Context) -> Result<aws_sdk_greengrassv2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_greengrassv2::Client>("aws_sdk_greengrassv2", context.max_body_bytes(), || {
        let config = aws_sdk_greengrassv2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_greengrassv2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeComponent" | "describe_component" | "ListClientDevicesAssociatedWithCoreDevice" | "list_client_devices_associated_with_core_device" | "ListComponentVersions" | "list_component_versions" | "ListComponents" | "list_components" | "ListCoreDevices" | "list_core_devices" | "ListDeployments" | "list_deployments")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeComponent" | "describe_component" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_component::invoke(context, input)); future.await }
        "ListClientDevicesAssociatedWithCoreDevice" | "list_client_devices_associated_with_core_device" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_client_devices_associated_with_core_device::invoke(context, input)); future.await }
        "ListComponentVersions" | "list_component_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_component_versions::invoke(context, input)); future.await }
        "ListComponents" | "list_components" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_components::invoke(context, input)); future.await }
        "ListCoreDevices" | "list_core_devices" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_core_devices::invoke(context, input)); future.await }
        "ListDeployments" | "list_deployments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_deployments::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "greengrassv2"))),
    }
}
