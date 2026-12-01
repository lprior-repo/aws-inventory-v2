use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "iot_wireless/op_create_destination.rs"]
mod op_create_destination;
#[path = "iot_wireless/op_create_device_profile.rs"]
mod op_create_device_profile;
#[path = "iot_wireless/op_create_service_profile.rs"]
mod op_create_service_profile;
#[path = "iot_wireless/op_create_wireless_device.rs"]
mod op_create_wireless_device;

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
        "CreateDestination" | "create_destination" => true,
        "CreateDeviceProfile" | "create_device_profile" => true,
        "CreateServiceProfile" | "create_service_profile" => true,
        "CreateWirelessDevice" | "create_wireless_device" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDestination" | "create_destination" => op_create_destination::invoke(context, input).await,
        "CreateDeviceProfile" | "create_device_profile" => op_create_device_profile::invoke(context, input).await,
        "CreateServiceProfile" | "create_service_profile" => op_create_service_profile::invoke(context, input).await,
        "CreateWirelessDevice" | "create_wireless_device" => op_create_wireless_device::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iot-wireless"))),
    }
}
