mod services {
pub(crate) mod iot;
pub(crate) mod iot_managed_integrations;
pub(crate) mod iot_wireless;
pub(crate) mod iotdeviceadvisor;
pub(crate) mod iotfleetwise;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"iot" => services::iot::supports(operation),
"iot-managed-integrations" => services::iot_managed_integrations::supports(operation),
"iot-wireless" => services::iot_wireless::supports(operation),
"iotdeviceadvisor" => services::iotdeviceadvisor::supports(operation),
"iotfleetwise" => services::iotfleetwise::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"iot" => services::iot::invoke(context, operation, input).await,
"iot-managed-integrations" => services::iot_managed_integrations::invoke(context, operation, input).await,
"iot-wireless" => services::iot_wireless::invoke(context, operation, input).await,
"iotdeviceadvisor" => services::iotdeviceadvisor::invoke(context, operation, input).await,
"iotfleetwise" => services::iotfleetwise::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
