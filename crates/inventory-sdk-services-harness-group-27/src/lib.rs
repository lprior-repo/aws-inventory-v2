mod services {
pub(crate) mod iot_wireless;
pub(crate) mod iotdeviceadvisor;
pub(crate) mod iotsecuretunneling;
pub(crate) mod iotsitewise;
pub(crate) mod iotthingsgraph;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"iot-wireless" => services::iot_wireless::supports(operation),
"iotdeviceadvisor" => services::iotdeviceadvisor::supports(operation),
"iotsecuretunneling" => services::iotsecuretunneling::supports(operation),
"iotsitewise" => services::iotsitewise::supports(operation),
"iotthingsgraph" => services::iotthingsgraph::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"iot-wireless" => services::iot_wireless::invoke(context, operation, input).await,
"iotdeviceadvisor" => services::iotdeviceadvisor::invoke(context, operation, input).await,
"iotsecuretunneling" => services::iotsecuretunneling::invoke(context, operation, input).await,
"iotsitewise" => services::iotsitewise::invoke(context, operation, input).await,
"iotthingsgraph" => services::iotthingsgraph::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
