mod services {
pub(crate) mod inspector2;
pub(crate) mod interconnect;
pub(crate) mod internetmonitor;
pub(crate) mod invoicing;
pub(crate) mod iot;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"inspector2" => services::inspector2::supports(operation),
"interconnect" => services::interconnect::supports(operation),
"internetmonitor" => services::internetmonitor::supports(operation),
"invoicing" => services::invoicing::supports(operation),
"iot" => services::iot::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"inspector2" => services::inspector2::invoke(context, operation, input).await,
"interconnect" => services::interconnect::invoke(context, operation, input).await,
"internetmonitor" => services::internetmonitor::invoke(context, operation, input).await,
"invoicing" => services::invoicing::invoke(context, operation, input).await,
"iot" => services::iot::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
