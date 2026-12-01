use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListDestinations" | "list_destinations" => true,
        "ListDeviceProfiles" | "list_device_profiles" => true,
        "ListFuotaTasks" | "list_fuota_tasks" => true,
        "ListMulticastGroups" | "list_multicast_groups" => true,
        "ListNetworkAnalyzerConfigurations" | "list_network_analyzer_configurations" => true,
        "ListServiceProfiles" | "list_service_profiles" => true,
        "ListWirelessDeviceImportTasks" | "list_wireless_device_import_tasks" => true,
        "ListWirelessDevices" | "list_wireless_devices" => true,
        "ListWirelessGatewayTaskDefinitions" | "list_wireless_gateway_task_definitions" => true,
        "ListWirelessGateways" | "list_wireless_gateways" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDestinations" | "list_destinations" => op_list_destinations::invoke(context, input).await,
        "ListDeviceProfiles" | "list_device_profiles" => op_list_device_profiles::invoke(context, input).await,
        "ListFuotaTasks" | "list_fuota_tasks" => op_list_fuota_tasks::invoke(context, input).await,
        "ListMulticastGroups" | "list_multicast_groups" => op_list_multicast_groups::invoke(context, input).await,
        "ListNetworkAnalyzerConfigurations" | "list_network_analyzer_configurations" => op_list_network_analyzer_configurations::invoke(context, input).await,
        "ListServiceProfiles" | "list_service_profiles" => op_list_service_profiles::invoke(context, input).await,
        "ListWirelessDeviceImportTasks" | "list_wireless_device_import_tasks" => op_list_wireless_device_import_tasks::invoke(context, input).await,
        "ListWirelessDevices" | "list_wireless_devices" => op_list_wireless_devices::invoke(context, input).await,
        "ListWirelessGatewayTaskDefinitions" | "list_wireless_gateway_task_definitions" => op_list_wireless_gateway_task_definitions::invoke(context, input).await,
        "ListWirelessGateways" | "list_wireless_gateways" => op_list_wireless_gateways::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iot-wireless"))),
    }
}
