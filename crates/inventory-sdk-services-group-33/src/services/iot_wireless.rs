use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "iot_wireless/op_list_destinations.rs"]
mod op_list_destinations;
#[path = "iot_wireless/op_list_device_profiles.rs"]
mod op_list_device_profiles;
#[path = "iot_wireless/op_list_fuota_tasks.rs"]
mod op_list_fuota_tasks;
#[path = "iot_wireless/op_list_multicast_groups.rs"]
mod op_list_multicast_groups;
#[path = "iot_wireless/op_list_network_analyzer_configurations.rs"]
mod op_list_network_analyzer_configurations;
#[path = "iot_wireless/op_list_service_profiles.rs"]
mod op_list_service_profiles;
#[path = "iot_wireless/op_list_wireless_device_import_tasks.rs"]
mod op_list_wireless_device_import_tasks;
#[path = "iot_wireless/op_list_wireless_devices.rs"]
mod op_list_wireless_devices;
#[path = "iot_wireless/op_list_wireless_gateway_task_definitions.rs"]
mod op_list_wireless_gateway_task_definitions;
#[path = "iot_wireless/op_list_wireless_gateways.rs"]
mod op_list_wireless_gateways;

fn client(context: &Context) -> Result<aws_sdk_iotwireless::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_iotwireless::Client>("aws_sdk_iotwireless", context.max_body_bytes(), || {
        let config = aws_sdk_iotwireless::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_iotwireless::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListDestinations" | "list_destinations" | "ListDeviceProfiles" | "list_device_profiles" | "ListFuotaTasks" | "list_fuota_tasks" | "ListMulticastGroups" | "list_multicast_groups" | "ListNetworkAnalyzerConfigurations" | "list_network_analyzer_configurations" | "ListServiceProfiles" | "list_service_profiles" | "ListWirelessDeviceImportTasks" | "list_wireless_device_import_tasks" | "ListWirelessDevices" | "list_wireless_devices" | "ListWirelessGatewayTaskDefinitions" | "list_wireless_gateway_task_definitions" | "ListWirelessGateways" | "list_wireless_gateways")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDestinations" | "list_destinations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_destinations::invoke(context, input)); future.await }
        "ListDeviceProfiles" | "list_device_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_device_profiles::invoke(context, input)); future.await }
        "ListFuotaTasks" | "list_fuota_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_fuota_tasks::invoke(context, input)); future.await }
        "ListMulticastGroups" | "list_multicast_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_multicast_groups::invoke(context, input)); future.await }
        "ListNetworkAnalyzerConfigurations" | "list_network_analyzer_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_network_analyzer_configurations::invoke(context, input)); future.await }
        "ListServiceProfiles" | "list_service_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_service_profiles::invoke(context, input)); future.await }
        "ListWirelessDeviceImportTasks" | "list_wireless_device_import_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_wireless_device_import_tasks::invoke(context, input)); future.await }
        "ListWirelessDevices" | "list_wireless_devices" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_wireless_devices::invoke(context, input)); future.await }
        "ListWirelessGatewayTaskDefinitions" | "list_wireless_gateway_task_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_wireless_gateway_task_definitions::invoke(context, input)); future.await }
        "ListWirelessGateways" | "list_wireless_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_wireless_gateways::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iot-wireless"))),
    }
}
