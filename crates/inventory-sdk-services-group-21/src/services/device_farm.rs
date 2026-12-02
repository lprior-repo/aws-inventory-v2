use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "device_farm/op_list_device_instances.rs"]
mod op_list_device_instances;
#[path = "device_farm/op_list_instance_profiles.rs"]
mod op_list_instance_profiles;
#[path = "device_farm/op_list_test_grid_projects.rs"]
mod op_list_test_grid_projects;
#[path = "device_farm/op_list_vpce_configurations.rs"]
mod op_list_vpce_configurations;

fn client(context: &Context) -> Result<aws_sdk_devicefarm::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_devicefarm::Client>("aws_sdk_devicefarm", context.max_body_bytes(), || {
        let config = aws_sdk_devicefarm::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_devicefarm::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListDeviceInstances" | "list_device_instances" | "ListInstanceProfiles" | "list_instance_profiles" | "ListTestGridProjects" | "list_test_grid_projects" | "ListVPCEConfigurations" | "list_vpce_configurations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDeviceInstances" | "list_device_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_device_instances::invoke(context, input)); future.await }
        "ListInstanceProfiles" | "list_instance_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_instance_profiles::invoke(context, input)); future.await }
        "ListTestGridProjects" | "list_test_grid_projects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_test_grid_projects::invoke(context, input)); future.await }
        "ListVPCEConfigurations" | "list_vpce_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_vpce_configurations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "device-farm"))),
    }
}
