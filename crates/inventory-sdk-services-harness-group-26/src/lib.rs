mod services {
pub(crate) mod internetmonitor;
pub(crate) mod invoicing;
pub(crate) mod iot;
pub(crate) mod iot_jobs_data_plane;
pub(crate) mod iot_managed_integrations;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"internetmonitor" => services::internetmonitor::supports(operation),
"invoicing" => services::invoicing::supports(operation),
"iot" => services::iot::supports(operation),
"iot-jobs-data-plane" => services::iot_jobs_data_plane::supports(operation),
"iot-managed-integrations" => services::iot_managed_integrations::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"internetmonitor" => services::internetmonitor::invoke(context, operation, input).await,
"invoicing" => services::invoicing::invoke(context, operation, input).await,
"iot" => services::iot::invoke(context, operation, input).await,
"iot-jobs-data-plane" => services::iot_jobs_data_plane::invoke(context, operation, input).await,
"iot-managed-integrations" => services::iot_managed_integrations::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
