mod services {
pub(crate) mod connecthealth;
pub(crate) mod continuum;
pub(crate) mod controltower;
pub(crate) mod cost_and_usage_report_service;
pub(crate) mod credentialbroker_control;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"connecthealth" => services::connecthealth::supports(operation),
"continuum" => services::continuum::supports(operation),
"controltower" => services::controltower::supports(operation),
"cost-and-usage-report-service" => services::cost_and_usage_report_service::supports(operation),
"credentialbroker-control" => services::credentialbroker_control::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"connecthealth" => services::connecthealth::invoke(context, operation, input).await,
"continuum" => services::continuum::invoke(context, operation, input).await,
"controltower" => services::controltower::invoke(context, operation, input).await,
"cost-and-usage-report-service" => services::cost_and_usage_report_service::invoke(context, operation, input).await,
"credentialbroker-control" => services::credentialbroker_control::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
